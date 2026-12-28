//! Loader functions and stack traces.

use crate::next::next;
use crate::util::{Lock, bytes};
use crate::{abi, musl, start};
use core::ffi::{CStr, c_char, c_int, c_long, c_ulonglong, c_void};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const LIBRARY: &CStr = c"/lib/libgcompat-rs.so.0";

/// `struct link_map` from <link.h>; the same in both libraries.
#[repr(C)]
pub struct LinkMap {
	pub addr: usize,
	name: *const c_char,
	dynamic: *const c_void,
	next: *mut LinkMap,
	prev: *mut LinkMap,
}

impl LinkMap {
	/// An address from the dynamic section.
	///
	/// # Safety
	/// This must be an entry of the loader's list.
	pub unsafe fn tag(&self, tag: usize) -> Option<usize> {
		// SAFETY: the dynamic section ends with a zero tag.
		unsafe {
			let mut d = self.dynamic.cast::<[usize; 2]>();
			while (*d)[0] != 0 {
				if (*d)[0] == tag {
					return Some(self.addr + (*d)[1]);
				}
				d = d.add(1);
			}
		}
		None
	}
}

#[repr(C)]
struct DlInfo {
	fname: *const c_char,
	fbase: *const c_void,
	sname: *const c_char,
	saddr: *const c_void,
}

/// `struct dl_find_object` from <dlfcn.h>.
#[repr(C)]
struct FindObject {
	flags: c_ulonglong,
	start: *const c_void,
	end: *const c_void,
	map: *mut LinkMap,
	eh_frame: *const c_void,
	reserved: [c_ulonglong; 7],
}

abi::layout! {
	LinkMap = "struct link_map" {};
	DlInfo = "Dl_info" {};
	FindObject = "struct dl_find_object" { eh_frame = "dlfo_eh_frame" };
}

/// musl answers `dlopen("libc.so.6")` with itself, and a lookup through that
/// handle would miss everything we add. Hand out our own library instead; musl's
/// libc is its dependency, so lookups reach both.
#[unsafe(no_mangle)]
unsafe extern "C" fn dlopen(file: *const c_char, flags: c_int) -> *mut c_void {
	const OURS: [&[u8]; 9] = [
		b"libc.so.6",
		b"libm.so.6",
		b"libpthread.so.0",
		b"libdl.so.2",
		b"librt.so.1",
		b"libutil.so.1",
		b"libresolv.so.2",
		b"libanl.so.1",
		b"libcrypt.so.1",
	];
	let dlopen = next!(dlopen: Open);
	// SAFETY: `file` is null or a C string.
	unsafe {
		if file.is_null() {
			return dlopen(file, flags);
		}
		if OURS.contains(&bytes(file)) {
			return dlopen(LIBRARY.as_ptr(), flags);
		}
		let handle = dlopen(file, flags);
		if !handle.is_null() && bytes(file).contains(&b'/') {
			learn_name(handle, dlopen);
		}
		handle
	}
}

type Open = unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void;

/// glibc lets a library that is already loaded satisfy a dependency on its
/// SONAME. musl knows a library that was loaded by path under no name until a
/// search finds the same file, so make it search in that directory once.
///
/// # Safety
/// `handle` comes from musl's dlopen, which is `dlopen`.
unsafe fn learn_name(handle: *mut c_void, dlopen: Open) {
	const DT_STRTAB: usize = 5;
	const DT_SONAME: usize = 14;
	const RTLD_LAZY: c_int = 1;
	const RTLD_NOLOAD: c_int = 4;
	const RTLD_DI_LINKMAP: c_int = 2;
	static LOCK: Lock = Lock::new();
	let room = start::SEARCH.load(Relaxed);
	let mut map: *mut LinkMap = core::ptr::null_mut();
	// SAFETY: musl never unloads the entry. `room` has ROOM writable bytes that
	// only this function changes, under the lock, and what follows them ends the
	// string. A search in another thread meanwhile sees at most one more
	// directory that does not have its file. RTLD_NOLOAD loads nothing and runs
	// no constructors, so nothing in there comes back for the lock.
	unsafe {
		if room.is_null() || musl::dlinfo(handle, RTLD_DI_LINKMAP, (&raw mut map).cast()) != 0 {
			return;
		}
		let map = &*map;
		let (Some(names), Some(soname)) = (map.tag(DT_STRTAB), map.tag(DT_SONAME)) else { return };
		// tag() takes the entry for an address; this one is an offset.
		let soname = (names + (soname - map.addr)) as *const c_char;
		let path = bytes(map.name);
		let Some(slash) = path.iter().rposition(|b| *b == b'/') else { return };
		let dir = if slash == 0 { &path[..1] } else { &path[..slash] };
		if path[slash + 1..] != *bytes(soname) || dir.len() >= start::ROOM || dir.iter().any(|b| matches!(b, b':' | b'\n')) {
			return;
		}
		let _held = LOCK.lock();
		room.copy_from_nonoverlapping(dir.as_ptr(), dir.len());
		if dlopen(soname, RTLD_LAZY | RTLD_NOLOAD).is_null() {
			// The caller's dlopen worked; leave it no error.
			musl::dlerror();
		}
		room.write_bytes(b':', dir.len());
	}
}

/// musl has one namespace. Loading into it works; asking for a new one fails,
/// because the caller would not get the separation it asked for.
#[unsafe(no_mangle)]
unsafe extern "C" fn dlmopen(ns: c_long, file: *const c_char, flags: c_int) -> *mut c_void {
	const LM_ID_BASE: c_long = 0;
	// SAFETY: passed on to the caller. The second path names no file: it makes
	// musl fail and leaves a readable dlerror().
	unsafe {
		if ns == LM_ID_BASE {
			return dlopen(file, flags);
		}
		dlopen(c"dlmopen (gcompat-rs has no link-map namespaces)".as_ptr(), flags)
	}
}

/// The link map entry of the object that has this file name pointer.
pub unsafe fn link_map(mut same: impl FnMut(&LinkMap) -> bool) -> *mut LinkMap {
	const RTLD_LAZY: c_int = 1;
	const RTLD_DI_LINKMAP: c_int = 2;
	// SAFETY: musl keeps the list for the life of the process and only appends.
	unsafe {
		let main = next!(dlopen: unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void)(core::ptr::null(), RTLD_LAZY);
		let mut m: *mut LinkMap = core::ptr::null_mut();
		if main.is_null() || musl::dlinfo(main, RTLD_DI_LINKMAP, (&raw mut m).cast()) != 0 {
			return core::ptr::null_mut();
		}
		while !m.is_null() && !same(&*m) {
			m = (*m).next;
		}
		m
	}
}

/// The symbol table entry that dladdr found. Its name pointer leads into the
/// object's string table, so the entry is the one that points at the same name.
unsafe fn symbol_entry(map: *const LinkMap, name: *const c_char) -> *mut c_void {
	const DT_STRTAB: usize = 5;
	const DT_SYMTAB: usize = 6;
	/// Size of `Elf64_Sym` or `Elf32_Sym`; both begin with the name's offset.
	const ENTRY: usize = if size_of::<usize>() == 8 { 24 } else { 16 };
	// SAFETY: dladdr took the name from this symbol table, so the search ends
	// inside it.
	unsafe {
		let (Some(names), Some(table)) = ((*map).tag(DT_STRTAB), (*map).tag(DT_SYMTAB)) else { return core::ptr::null_mut() };
		let mut entry = (table + ENTRY) as *mut u8;
		while names + entry.cast::<u32>().read() as usize != name as usize {
			entry = entry.add(ENTRY);
		}
		entry.cast()
	}
}

/// `dladdr` with one extra answer.
#[unsafe(no_mangle)]
unsafe extern "C" fn dladdr1(at: *const c_void, info: *mut DlInfo, extra: *mut *mut c_void, flags: c_int) -> c_int {
	const RTLD_DL_SYMENT: c_int = 1;
	const RTLD_DL_LINKMAP: c_int = 2;
	// SAFETY: the caller passes writable results.
	unsafe {
		if !(0..=RTLD_DL_LINKMAP).contains(&flags) || musl::dladdr(at, info.cast()) == 0 {
			return 0;
		}
		if flags != 0 {
			let name = (*info).fname;
			let m = link_map(|m| m.name == name);
			if m.is_null() {
				return 0;
			}
			*extra = if flags != RTLD_DL_SYMENT {
				m.cast()
			} else if (*info).sname.is_null() {
				core::ptr::null_mut()
			} else {
				symbol_entry(m, (*info).sname)
			};
		}
	}
	1
}

/// Finds the unwind table for a code address. libgcc calls this first when it
/// was built against glibc 2.35 or later.
#[unsafe(no_mangle)]
unsafe extern "C" fn _dl_find_object(pc: *const c_void, out: *mut FindObject) -> c_int {
	struct Query {
		pc: usize,
		base: usize,
		range: (usize, usize),
		eh_frame: usize,
	}
	unsafe extern "C" fn visit(info: *mut abi::DlPhdrInfo, _: usize, q: *mut c_void) -> c_int {
		const PT_LOAD: u32 = 1;
		const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
		// SAFETY: musl passes a valid record; `q` is our Query.
		unsafe {
			let (info, q) = (&*info, &mut *q.cast::<Query>());
			let ph = core::slice::from_raw_parts(info.phdr, info.phnum as usize);
			let load = || ph.iter().filter(|p| p.kind == PT_LOAD).map(|p| (info.addr + p.vaddr, info.addr + p.vaddr + p.memsz));
			if !load().any(|(a, b)| (a..b).contains(&q.pc)) {
				return 0;
			}
			q.base = info.addr;
			q.range = (load().map(|r| r.0).min().unwrap_or(0), load().map(|r| r.1).max().unwrap_or(0));
			q.eh_frame = ph.iter().find(|p| p.kind == PT_GNU_EH_FRAME).map_or(0, |p| info.addr + p.vaddr);
			1
		}
	}
	let mut q = Query { pc: pc as usize, base: 0, range: (0, 0), eh_frame: 0 };
	// SAFETY: the callback matches; `out` is writable by contract.
	unsafe {
		if musl::dl_iterate_phdr(visit, (&raw mut q).cast()) == 0 || q.eh_frame == 0 {
			return -1;
		}
		(*out).flags = 0;
		(*out).start = q.range.0 as *const c_void;
		(*out).end = q.range.1 as *const c_void;
		(*out).map = link_map(|m| m.addr == q.base);
		(*out).eh_frame = q.eh_frame as *const c_void;
	}
	0
}

// ---- Stack traces -----------------------------------------------------------

type GetIp = unsafe extern "C" fn(*mut c_void) -> usize;
type Trace = unsafe extern "C" fn(unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int, *mut c_void) -> c_int;

/// The unwinder lives in libgcc_s, which glibc loads for this purpose too.
fn unwinder() -> Option<(Trace, GetIp)> {
	static TRACE: AtomicUsize = AtomicUsize::new(0);
	static GET_IP: AtomicUsize = AtomicUsize::new(0);
	const RTLD_NOW: c_int = 2;
	// SAFETY: both functions have these signatures in the C++ ABI.
	unsafe {
		if TRACE.load(Relaxed) == 0 {
			let h = dlopen(c"libgcc_s.so.1".as_ptr(), RTLD_NOW);
			if h.is_null() {
				return None;
			}
			GET_IP.store(musl::dlsym(h, c"_Unwind_GetIP".as_ptr()) as usize, Relaxed);
			TRACE.store(musl::dlsym(h, c"_Unwind_Backtrace".as_ptr()) as usize, Relaxed);
		}
		let (t, g) = (TRACE.load(Relaxed), GET_IP.load(Relaxed));
		(t != 0 && g != 0).then(|| (core::mem::transmute::<usize, Trace>(t), core::mem::transmute::<usize, GetIp>(g)))
	}
}

/// Zero frames when libgcc_s is not installed.
#[unsafe(no_mangle)]
unsafe extern "C" fn backtrace(buf: *mut *mut c_void, n: c_int) -> c_int {
	struct Walk {
		buf: *mut *mut c_void,
		max: usize,
		at: usize,
		skip: usize,
		get_ip: GetIp,
	}
	unsafe extern "C" fn step(ctx: *mut c_void, w: *mut c_void) -> c_int {
		const STOP: c_int = 5;
		// SAFETY: `w` is our Walk and `ctx` the unwinder's context.
		unsafe {
			let w = &mut *w.cast::<Walk>();
			let ip = (w.get_ip)(ctx);
			if w.skip > 0 {
				w.skip -= 1;
				return 0;
			}
			if w.at == w.max || ip == 0 {
				return STOP;
			}
			*w.buf.add(w.at) = ip as *mut c_void;
			w.at += 1;
			0
		}
	}
	let Some((trace, get_ip)) = unwinder().filter(|_| n > 0) else { return 0 };
	// The first frame is this function.
	let mut w = Walk { buf, max: n as usize, at: 0, skip: 1, get_ip };
	// SAFETY: `buf` has room for `n` entries.
	unsafe { trace(step, (&raw mut w).cast()) };
	w.at as c_int
}

/// `file(function+0xoffset) [0xaddress]`
unsafe fn describe(at: *mut c_void, out: &mut [u8; 1024]) -> usize {
	let mut i = DlInfo { fname: core::ptr::null(), fbase: core::ptr::null(), sname: core::ptr::null(), saddr: core::ptr::null() };
	let (p, n) = (out.as_mut_ptr().cast(), out.len());
	// SAFETY: the buffer is passed with its size; dladdr accepts any address.
	let r = unsafe {
		if musl::dladdr(at, (&raw mut i).cast()) == 0 || i.fname.is_null() {
			crate::printf::snprintf(p, n, c"[%p]".as_ptr(), at)
		} else {
			let (name, from) = if i.sname.is_null() { (c"".as_ptr(), i.fbase) } else { (i.sname, i.saddr) };
			let off = at as usize - from as usize;
			crate::printf::snprintf(p, n, c"%s(%s+0x%lx) [%p]".as_ptr(), i.fname, name, off, at)
		}
	};
	(r.max(0) as usize).min(n - 1)
}

/// One `malloc` block: the pointers, then the texts.
#[unsafe(no_mangle)]
unsafe extern "C" fn backtrace_symbols(buf: *const *mut c_void, n: c_int) -> *mut *mut c_char {
	let n = n.max(0) as usize;
	let mut text = [0u8; 1024];
	// SAFETY: `buf` has `n` entries; the block grows before each write.
	unsafe {
		let mut used = n * size_of::<*mut c_char>();
		let mut block = musl::malloc(used.max(1)).cast::<u8>();
		for i in 0..n {
			let len = describe(*buf.add(i), &mut text) + 1;
			let bigger = if block.is_null() { block } else { musl::realloc(block.cast(), used + len).cast::<u8>() };
			if bigger.is_null() {
				musl::free(block.cast());
				return core::ptr::null_mut();
			}
			block = bigger;
			core::ptr::copy_nonoverlapping(text.as_ptr(), block.add(used), len);
			// Offsets first; the block may still move.
			*block.cast::<usize>().add(i) = used;
			used += len;
		}
		for i in 0..n {
			let slot = block.cast::<usize>().add(i);
			*slot += block as usize;
		}
		block.cast()
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn backtrace_symbols_fd(buf: *const *mut c_void, n: c_int, fd: c_int) {
	let mut text = [0u8; 1024];
	for i in 0..n.max(0) as usize {
		// SAFETY: `buf` has `n` entries; the text ends inside the buffer.
		unsafe {
			let len = describe(*buf.add(i), &mut text);
			text[len] = b'\n';
			musl::write(fd, text.as_ptr().cast(), len + 1);
		}
	}
}

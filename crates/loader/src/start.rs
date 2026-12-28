//! Architecture-independent part of the loader.

use crate::arch::{self, die, syscall};
use core::ffi::{CStr, c_char};

/// Where the compat library is installed. `xtask build` puts it there.
const LIBRARY: &[u8] = b"/lib/libgcompat-rs.so.0";
const PRELOAD: &[u8] = b"LD_PRELOAD=";
/// Searched after LD_LIBRARY_PATH and before Alpine's own directories: the
/// place for glibc builds of libraries whose layout depends on the C library,
/// first of all libstdc++.so.6.
const DIRECTORY: &[u8] = b"/usr/lib/gcompat-rs";
const PATH: &[u8] = b"LD_LIBRARY_PATH=";
/// Room at the front of the search path, where the library's `dlopen` names a
/// directory for a moment. musl skips empty entries.
const ROOM: &[u8] = &[b':'; 1024];

const AT_PAGESZ: usize = 6;
const AT_BASE: usize = 7;
const PT_LOAD: u32 = 1;
const DT_RELA: usize = 7;
const DT_RELASZ: usize = 8;
const DT_RELR: usize = 36;
const DT_RELRSZ: usize = 35;
const MAP_PRIVATE: usize = 2;
const MAP_FIXED: usize = 0x10;
const MAP_ANON: usize = 0x20;

#[repr(C)]
struct Ehdr {
	ident: [u8; 16],
	kind: u16,
	machine: u16,
	version: u32,
	entry: usize,
	phoff: usize,
	shoff: usize,
	flags: u32,
	ehsize: u16,
	phentsize: u16,
	phnum: u16,
	rest: [u16; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Phdr {
	kind: u32,
	flags: u32,
	offset: usize,
	vaddr: usize,
	paddr: usize,
	filesz: usize,
	memsz: usize,
	align: usize,
}

/// The block the kernel leaves on the stack: argc, argv, envp, auxv.
struct Args {
	argc: usize,
	argv: *mut *mut c_char,
	envp: *mut *mut c_char,
	envc: usize,
	auxv: *mut [usize; 2],
	auxc: usize,
}

impl Args {
	/// # Safety
	/// `sp` must be the stack pointer the kernel handed to a new process.
	unsafe fn read(sp: *mut usize) -> Args {
		// SAFETY: the kernel terminates envp with a null pointer and auxv with
		// an AT_NULL pair, so each walk stays inside the block.
		unsafe {
			let argc = *sp;
			let argv = sp.add(1).cast::<*mut c_char>();
			let envp = argv.add(argc + 1);
			let mut envc = 0;
			while !(*envp.add(envc)).is_null() {
				envc += 1;
			}
			let auxv = envp.add(envc + 1).cast::<[usize; 2]>();
			let mut auxc = 0;
			while (*auxv.add(auxc))[0] != 0 {
				auxc += 1;
			}
			Args { argc, argv, envp, envc, auxv, auxc: auxc + 1 }
		}
	}

	unsafe fn aux(&self, tag: usize) -> usize {
		for i in 0..self.auxc {
			// SAFETY: i is below the count found by `read`.
			let [t, v] = unsafe { *self.auxv.add(i) };
			if t == tag {
				return v;
			}
		}
		0
	}

	/// The value of an environment variable given with its equals sign, or
	/// nothing.
	unsafe fn env(&self, name: &[u8]) -> &'static [u8] {
		for i in 0..self.envc {
			// SAFETY: envp holds envc valid C strings.
			let s = unsafe { CStr::from_ptr(*self.envp.add(i)) }.to_bytes();
			if let Some(v) = s.strip_prefix(name) {
				return v;
			}
		}
		b""
	}

	/// The two entries we put in front of the environment, in pieces. musl takes
	/// the first entry of a name. The library removes both again at start, which
	/// leaves the program with the environment it was given.
	unsafe fn added(&self) -> [[&'static [u8]; 6]; 2] {
		// SAFETY: `self` was read from a valid block.
		let (libs, path) = unsafe { (self.env(PRELOAD), self.env(PATH)) };
		added(libs, path)
	}
}

fn added<'a>(libs: &'a [u8], path: &'a [u8]) -> [[&'a [u8]; 6]; 2] {
	let colon = |s: &[u8]| -> &'static [u8] { if s.is_empty() { b"" } else { b":" } };
	[[PRELOAD, LIBRARY, colon(libs), libs, b"", b"\0"], [PATH, ROOM, path, colon(path), DIRECTORY, b"\0"]]
}

/// First call from `_start`: relocate ourselves, then size the new stack block.
///
/// # Safety
/// Called once by `_start` with the kernel's stack pointer, our load address and
/// our dynamic section.
pub unsafe extern "C" fn gcrs_stack_need(sp: *mut usize, base: usize, dynamic: *const [usize; 2]) -> usize {
	// SAFETY: the arguments are what `_start` passes; nothing before this line
	// uses data that needs relocation.
	unsafe {
		relocate(base, dynamic);
		let a = Args::read(sp);
		let words = 1 + a.argc + 1 + a.envc + 3 + a.auxc * 2;
		let text: usize = a.added().iter().flatten().map(|p| p.len()).sum();
		(words * size_of::<usize>() + text + 31) & !15
	}
}

/// # Safety
/// `base` and `dynamic` must describe this very object. Uses no static data
/// itself, because that is what it makes usable.
#[inline(always)]
unsafe fn relocate(base: usize, dynamic: *const [usize; 2]) {
	let (mut rela, mut relasz, mut relr, mut relrsz) = (0, 0, 0, 0);
	// SAFETY: the linker terminates the dynamic section with DT_NULL and
	// describes the two tables with it; all their targets are our own data.
	unsafe {
		let mut d = dynamic;
		while (*d)[0] != 0 {
			let [t, v] = *d;
			if t == DT_RELA {
				rela = v;
			} else if t == DT_RELASZ {
				relasz = v;
			} else if t == DT_RELR {
				relr = v;
			} else if t == DT_RELRSZ {
				relrsz = v;
			}
			d = d.add(1);
		}
		let r = (base + rela) as *const [usize; 3];
		for i in 0..relasz / size_of::<[usize; 3]>() {
			let [offset, info, addend] = *r.add(i);
			if info & 0xffff_ffff == arch::R_RELATIVE {
				*((base + offset) as *mut usize) = base + addend;
			}
		}
		let r = (base + relr) as *const usize;
		let mut at = core::ptr::null_mut::<usize>();
		for i in 0..relrsz / size_of::<usize>() {
			let mut e = *r.add(i);
			if e & 1 == 0 {
				at = (base + e) as *mut usize;
				*at += base;
				at = at.add(1);
			} else {
				let mut p = at;
				e >>= 1;
				while e != 0 {
					if e & 1 != 0 {
						*p += base;
					}
					p = p.add(1);
					e >>= 1;
				}
				at = at.add(usize::BITS as usize - 1);
			}
		}
	}
}

/// Second call from `_start`: build the new block at `new` and return the
/// address to jump to.
///
/// # Safety
/// `sp` as for `gcrs_stack_need`, `new` the space of the size it returned.
pub unsafe extern "C" fn gcrs_boot(sp: *mut usize, new: *mut usize) -> usize {
	// SAFETY: `sp` comes from the kernel.
	let a = unsafe { Args::read(sp) };
	// SAFETY: `a` was read from a valid block.
	if unsafe { a.aux(AT_BASE) } == 0 {
		// SAFETY: as above.
		unsafe { run_as_command(&a) }
	}
	// SAFETY: the page size comes from the kernel.
	let (base, entry) = unsafe { map_musl(a.aux(AT_PAGESZ)) };

	// SAFETY: `gcrs_stack_need` sized `new` for exactly these writes: the same
	// words plus two environment pointers, followed by their text.
	unsafe {
		let mut w = new;
		let mut put = |v: usize| {
			*w = v;
			w = w.add(1);
		};
		put(a.argc);
		for i in 0..=a.argc {
			put(*a.argv.add(i) as usize);
		}
		let words = 1 + a.argc + 1 + a.envc + 3 + a.auxc * 2;
		let mut text = new.add(words).cast::<u8>();
		for entry in &a.added() {
			put(text as usize);
			for part in entry {
				core::ptr::copy_nonoverlapping(part.as_ptr(), text, part.len());
				text = text.add(part.len());
			}
		}
		for i in 0..a.envc {
			put(*a.envp.add(i) as usize);
		}
		put(0);
		for i in 0..a.auxc {
			let [t, v] = *a.auxv.add(i);
			put(t);
			put(if t == AT_BASE { base } else { v });
		}
	}
	entry
}

/// Map musl's loader the way the kernel would. Returns its base and entry.
unsafe fn map_musl(page: usize) -> (usize, usize) {
	const FAIL: &[u8] = b"gcompat-rs loader: cannot map musl's loader from /lib\n";
	let ok = |r: isize| if r < 0 && r > -4096 { die(FAIL) } else { r as usize };
	let down = |v: usize| v & !(page - 1);
	let up = |v: usize| down(v + page - 1);
	// SAFETY: plain file reads into local buffers, and mappings inside a range
	// that the first mmap reserved for us.
	unsafe {
		const AT_FDCWD: usize = -100isize as usize;
		const O_CLOEXEC: usize = 0o2000000;
		let path = arch::MUSL_LOADER.as_ptr() as usize;
		let fd = ok(syscall(arch::SYS_OPENAT, [AT_FDCWD, path, O_CLOEXEC, 0, 0, 0]));
		let mut head = core::mem::MaybeUninit::<Ehdr>::uninit();
		let n = ok(syscall(arch::SYS_PREAD64, [fd, head.as_mut_ptr() as usize, size_of::<Ehdr>(), 0, 0, 0]));
		if n != size_of::<Ehdr>() {
			die(FAIL)
		}
		let head = head.assume_init();
		let count = head.phnum as usize;
		let mut table = [const { core::mem::MaybeUninit::<Phdr>::uninit() }; 16];
		let bytes = count * size_of::<Phdr>();
		if head.ident[..5] != *b"\x7fELF\x02"
			|| head.machine != arch::MACHINE
			|| count > table.len()
			|| ok(syscall(arch::SYS_PREAD64, [fd, table.as_mut_ptr() as usize, bytes, head.phoff, 0, 0])) != bytes
		{
			die(FAIL)
		}
		let loads = || table[..count].iter().map(|p| p.assume_init()).filter(|p| p.kind == PT_LOAD);
		let low = down(loads().map(|p| p.vaddr).min().unwrap_or(0));
		let high = up(loads().map(|p| p.vaddr + p.memsz).max().unwrap_or(0));
		let anon = MAP_PRIVATE | MAP_ANON;
		let none = -1isize as usize;
		let area = ok(syscall(arch::SYS_MMAP, [0, high - low, 0, anon, none, 0]));
		let base = area - low;
		for p in loads() {
			// ELF says R=4 W=2 X=1; mmap says R=1 W=2 X=4.
			let f = p.flags as usize;
			let prot = f >> 2 & 1 | f & 2 | (f & 1) << 2;
			let start = base + down(p.vaddr);
			let file_end = base + p.vaddr + p.filesz;
			let mem_end = base + p.vaddr + p.memsz;
			ok(syscall(arch::SYS_MMAP, [start, up(file_end) - start, prot, MAP_PRIVATE | MAP_FIXED, fd, down(p.offset)]));
			if p.memsz > p.filesz {
				for b in file_end..up(file_end).min(mem_end) {
					*(b as *mut u8) = 0;
				}
				if mem_end > up(file_end) {
					let rest = up(mem_end) - up(file_end);
					ok(syscall(arch::SYS_MMAP, [up(file_end), rest, prot, anon | MAP_FIXED, none, 0]));
				}
			}
		}
		syscall(arch::SYS_CLOSE, [fd, 0, 0, 0, 0, 0]);
		(base, base + head.entry)
	}
}

/// `ld-linux-*.so.1 [options] program [args]`: pass it on to musl's loader,
/// which takes the same options under the same names.
unsafe fn run_as_command(a: &Args) -> ! {
	const USAGE: &[u8] = b"gcompat-rs loader (experimental glibc compatibility for musl)\n\
		usage: ld-linux [--library-path PATH] [--preload LIBS] [--argv0 NAME] [--list] PROGRAM [ARGS]\n";
	const MANY: &[u8] = b"gcompat-rs loader: argument list too long; run the program directly\n";

	struct List<const N: usize>([*const c_char; N], usize);
	impl<const N: usize> List<N> {
		fn push(&mut self, p: *const c_char) {
			// The last slot stays null to end the list.
			if self.1 + 1 >= N {
				die(MANY)
			}
			self.0[self.1] = p;
			self.1 += 1;
		}
	}
	let mut argv = List([core::ptr::null(); 1024], 0);
	let mut envp = List([core::ptr::null(); 1024], 0);
	let mut text = [0u8; 4096 + ROOM.len()];
	let mut len = 0;
	// SAFETY: `a` was read from a valid block.
	let (old, mut path) = unsafe { (a.env(PRELOAD), a.env(PATH)) };
	let mut libs: &[u8] = b"";

	// SAFETY: argv holds argc valid C strings, envp envc of them.
	let arg = |i: usize| unsafe { *a.argv.add(i) };
	argv.push(arg(0));
	let mut i = 1;
	while i < a.argc {
		// SAFETY: as above.
		let s = unsafe { CStr::from_ptr(arg(i)) }.to_bytes();
		match s {
			b"--argv0" if i + 1 < a.argc => {
				argv.push(arg(i));
				argv.push(arg(i + 1));
				i += 2;
			}
			b"--library-path" | b"--preload" if i + 1 < a.argc => {
				// SAFETY: as above.
				let v = unsafe { CStr::from_ptr(arg(i + 1)) }.to_bytes();
				*(if s == b"--preload" { &mut libs } else { &mut path }) = v;
				i += 2;
			}
			b"--list" => {
				argv.push(arg(i));
				i += 1;
			}
			b"--inhibit-cache" => i += 1,
			_ if s.starts_with(b"--") => die(USAGE),
			_ => break,
		}
	}
	if i == a.argc {
		die(USAGE)
	}
	argv.push(c"--".as_ptr());
	while i < a.argc {
		argv.push(arg(i));
		i += 1;
	}
	let [preload, search] = added(old, path);
	let (head, end) = preload.split_at(preload.len() - 1);
	let more: [&[u8]; 2] = if libs.is_empty() { [b"", b""] } else { [b":", libs] };
	let mut second = 0;
	for (n, parts) in [head, &more, end, &search].into_iter().enumerate() {
		if n == 3 {
			second = len;
		}
		for s in parts {
			if len + s.len() >= text.len() {
				die(MANY)
			}
			text[len..len + s.len()].copy_from_slice(s);
			len += s.len();
		}
	}
	envp.push(text.as_ptr().cast());
	envp.push(text[second..].as_ptr().cast());
	for i in 0..a.envc {
		// SAFETY: as above.
		envp.push(unsafe { *a.envp.add(i) });
	}
	let path = arch::MUSL_LOADER.as_ptr() as usize;
	// SAFETY: both lists are null-terminated arrays of C strings.
	unsafe {
		syscall(arch::SYS_EXECVE, [path, argv.0.as_ptr() as usize, envp.0.as_ptr() as usize, 0, 0, 0]);
	}
	die(b"gcompat-rs loader: cannot run musl's loader\n")
}

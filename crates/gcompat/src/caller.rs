//! Which libc the calling code was built for.
//!
//! A glibc program on Alpine still uses Alpine's own libstdc++, OpenSSL and so
//! on, which are musl builds. When an override changes a binary interface, those
//! libraries must keep getting musl's version. The return address tells which
//! object called, and its symbol versions tell what it was linked against.

use crate::{abi, musl};
use core::ffi::{CStr, c_int, c_void};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
const DT_STRTAB: usize = 5;
const DT_VERNEED: usize = 0x6fff_fffe;

/// Exports `$name` as a jump to `$imp` that adds the return address as an extra
/// argument. `$index` is the number of arguments the C function takes.
macro_rules! with_caller {
	($name:ident, $index:tt, $imp:path) => {
		#[unsafe(no_mangle)]
		#[unsafe(naked)]
		unsafe extern "C" fn $name() {
			#[cfg(target_arch = "aarch64")]
			core::arch::naked_asm!(concat!("mov x", stringify!($index), ", x30"), "b {f}", f = sym $imp);
			#[cfg(target_arch = "x86_64")]
			core::arch::naked_asm!(crate::caller::with_caller!(@x86 $index), "jmp {f}", f = sym $imp, options(att_syntax));
		}
	};
	(@x86 1) => { "mov (%rsp), %rsi" };
	(@x86 2) => { "mov (%rsp), %rdx" };
	(@x86 3) => { "mov (%rsp), %rcx" };
	(@x86 4) => { "mov (%rsp), %r8" };
	(@x86 5) => { "mov (%rsp), %r9" };
}
pub(crate) use with_caller;

// musl never unmaps a library, so an answer for a page stays right.
static CACHE: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];

struct Query<'a> {
	addr: usize,
	/// A version, or the beginning of one.
	version: &'a [u8],
	whole: bool,
	found: bool,
}

/// True when `addr` lies in an object linked against glibc symbol versions.
pub fn is_glibc(addr: usize) -> bool {
	let page = addr >> 12;
	let slot = &CACHE[page % CACHE.len()];
	let v = slot.load(Relaxed);
	if v >> 1 == page {
		return v & 1 != 0;
	}
	// JIT-generated code belongs to no object; it can only follow glibc's rules,
	// because the program that wrote it does.
	let mut q = Query { addr, version: b"GLIBC_", whole: false, found: true };
	// SAFETY: the callback matches the C signature and gets `q` back.
	unsafe { musl::dl_iterate_phdr(visit, (&raw mut q).cast()) };
	slot.store(page << 1 | q.found as usize, Relaxed);
	q.found
}

/// Whether the object at `addr` was linked against this very version, which
/// tells which of two versions of a symbol it wants.
pub fn needs(addr: usize, version: &CStr) -> bool {
	let mut q = Query { addr, version: version.to_bytes(), whole: true, found: false };
	// SAFETY: as above.
	unsafe { musl::dl_iterate_phdr(visit, (&raw mut q).cast()) };
	q.found
}

unsafe extern "C" fn visit(info: *mut abi::DlPhdrInfo, _: usize, q: *mut c_void) -> c_int {
	// SAFETY: musl passes a valid record; `q` is the Query of the functions above. The
	// dynamic section and version list of a loaded object stay mapped, and musl
	// leaves the addresses in it unrelocated.
	unsafe {
		let q = &mut *q.cast::<Query>();
		let info = &*info;
		let ph = core::slice::from_raw_parts(info.phdr, info.phnum as usize);
		let base = info.addr;
		if !ph.iter().any(|p| p.kind == PT_LOAD && (base + p.vaddr..base + p.vaddr + p.memsz).contains(&q.addr)) {
			return 0;
		}
		q.found = false;
		let Some(d) = ph.iter().find(|p| p.kind == PT_DYNAMIC) else { return 1 };
		let (mut strings, mut need) = (0, 0);
		let mut d = (base + d.vaddr) as *const [usize; 2];
		while (*d)[0] != 0 {
			match (*d)[0] {
				DT_STRTAB => strings = (*d)[1],
				DT_VERNEED => need = (*d)[1],
				_ => {}
			}
			d = d.add(1);
		}
		if need == 0 || strings == 0 {
			return 1;
		}
		let mut n = (base + need) as *const u8;
		loop {
			// Elf_Verneed: version u16, cnt u16, file, aux, next (u32 each).
			let [_, _, aux, next] = *n.cast::<[u32; 4]>();
			let mut a = n.add(aux as usize);
			loop {
				// Elf_Vernaux: hash u32, flags u16, other u16, name, next.
				let [_, _, name, step] = *a.cast::<[u32; 4]>();
				let v = CStr::from_ptr((base + strings + name as usize) as *const _).to_bytes();
				if if q.whole { v == q.version } else { v.starts_with(q.version) } {
					q.found = true;
					return 1;
				}
				if step == 0 {
					break;
				}
				a = a.add(step as usize);
			}
			if next == 0 {
				return 1;
			}
			n = n.add(next as usize);
		}
	}
}

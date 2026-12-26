//! Everything in the loader that depends on the CPU.

use core::arch::{asm, global_asm};

#[cfg(target_arch = "aarch64")]
mod imp {
	use super::*;

	pub const MUSL_LOADER: &core::ffi::CStr = c"/lib/ld-musl-aarch64.so.1";
	pub const MACHINE: u16 = 183;
	pub const R_RELATIVE: usize = 1027;
	pub const SYS_OPENAT: usize = 56;
	pub const SYS_CLOSE: usize = 57;
	pub const SYS_PREAD64: usize = 67;
	pub const SYS_WRITE: usize = 64;
	pub const SYS_EXIT_GROUP: usize = 94;
	pub const SYS_EXECVE: usize = 221;
	pub const SYS_MMAP: usize = 222;

	// x0 = the kernel's stack pointer. `gcrs_stack_need` says how much room the
	// rebuilt argument block takes; `gcrs_boot` fills it and returns musl's entry.
	global_asm!(
		".globl _start",
		".type _start,%function",
		"_start:",
		"mov x29, #0",
		"mov x30, #0",
		"mov x19, sp",
		"mov x0, sp",
		"adrp x1, __ehdr_start",
		"add x1, x1, :lo12:__ehdr_start",
		"adrp x2, _DYNAMIC",
		"add x2, x2, :lo12:_DYNAMIC",
		"bl {need}",
		"sub sp, sp, x0",
		"mov x0, x19",
		"mov x1, sp",
		"bl {boot}",
		"mov x16, x0",
		"mov x0, #0",
		"br x16",
		".size _start, .-_start",
		need = sym crate::start::gcrs_stack_need,
		boot = sym crate::start::gcrs_boot,
	);

	pub unsafe fn syscall(n: usize, a: [usize; 6]) -> isize {
		let r: isize;
		// SAFETY: the Linux aarch64 syscall convention; only x0 is written. The
		// caller vouches for the arguments.
		unsafe {
			asm!("svc #0", in("x8") n, inlateout("x0") a[0] => r, in("x1") a[1], in("x2") a[2],
				in("x3") a[3], in("x4") a[4], in("x5") a[5], options(nostack));
		}
		r
	}
}

#[cfg(target_arch = "x86_64")]
mod imp {
	use super::*;

	pub const MUSL_LOADER: &core::ffi::CStr = c"/lib/ld-musl-x86_64.so.1";
	pub const MACHINE: u16 = 62;
	pub const R_RELATIVE: usize = 8;
	pub const SYS_OPENAT: usize = 257;
	pub const SYS_CLOSE: usize = 3;
	pub const SYS_PREAD64: usize = 17;
	pub const SYS_WRITE: usize = 1;
	pub const SYS_EXIT_GROUP: usize = 231;
	pub const SYS_EXECVE: usize = 59;
	pub const SYS_MMAP: usize = 9;

	global_asm!(
		".globl _start",
		".type _start,@function",
		"_start:",
		"xor %ebp, %ebp",
		"mov %rsp, %r12",
		"mov %rsp, %rdi",
		"lea __ehdr_start(%rip), %rsi",
		"lea _DYNAMIC(%rip), %rdx",
		"call {need}",
		"sub %rax, %rsp",
		"mov %r12, %rdi",
		"mov %rsp, %rsi",
		"call {boot}",
		"xor %edx, %edx",
		"jmp *%rax",
		".size _start, .-_start",
		need = sym crate::start::gcrs_stack_need,
		boot = sym crate::start::gcrs_boot,
		options(att_syntax),
	);

	pub unsafe fn syscall(n: usize, a: [usize; 6]) -> isize {
		let r: isize;
		// SAFETY: the Linux x86_64 syscall convention, with its two clobbers
		// declared. The caller vouches for the arguments.
		unsafe {
			asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a[0], in("rsi") a[1],
				in("rdx") a[2], in("r10") a[3], in("r8") a[4], in("r9") a[5],
				lateout("rcx") _, lateout("r11") _, options(nostack));
		}
		r
	}
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
compile_error!("the loader has no port for this architecture yet; see docs/porting.md");

pub use imp::*;

pub fn die(msg: &[u8]) -> ! {
	// SAFETY: write takes a valid buffer; exit_group takes no pointers and does
	// not return.
	unsafe {
		syscall(SYS_WRITE, [2, msg.as_ptr() as usize, msg.len(), 0, 0, 0]);
		loop {
			syscall(SYS_EXIT_GROUP, [127, 0, 0, 0, 0, 0]);
		}
	}
}

// The compiler may turn loops and copies into calls to these. They are hidden
// so that loading this file as a library never replaces musl's versions.
macro_rules! hidden {
	($name:literal, $imp:path, $jump:literal) => {
		global_asm!(
			concat!(".globl ", $name),
			concat!(".hidden ", $name),
			concat!($name, ":"),
			concat!($jump, " {f}"),
			f = sym $imp,
		);
	};
}
#[cfg(target_arch = "aarch64")]
macro_rules! mem_symbols {
	() => {
		hidden!("memcpy", copy, "b");
		hidden!("memset", fill, "b");
		hidden!("bcmp", differ, "b");
		hidden!("strlen", length, "b");
	};
}
#[cfg(target_arch = "x86_64")]
macro_rules! mem_symbols {
	() => {
		hidden!("memcpy", copy, "jmp");
		hidden!("memset", fill, "jmp");
		hidden!("bcmp", differ, "jmp");
		hidden!("strlen", length, "jmp");
	};
}
mem_symbols!();

unsafe extern "C" fn copy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
	for i in 0..n {
		// SAFETY: the caller passes n readable and n writable bytes. Volatile
		// access keeps this loop from being compiled into a call to itself.
		unsafe { d.add(i).write_volatile(s.add(i).read_volatile()) }
	}
	d
}

unsafe extern "C" fn fill(d: *mut u8, c: i32, n: usize) -> *mut u8 {
	for i in 0..n {
		// SAFETY: as for `copy`.
		unsafe { d.add(i).write_volatile(c as u8) }
	}
	d
}

unsafe extern "C" fn differ(a: *const u8, b: *const u8, n: usize) -> i32 {
	for i in 0..n {
		// SAFETY: the caller passes two blocks of n bytes; volatile as above.
		if unsafe { a.add(i).read_volatile() != b.add(i).read_volatile() } {
			return 1;
		}
	}
	0
}

unsafe extern "C" fn length(s: *const u8) -> usize {
	let mut n = 0;
	// SAFETY: `s` ends with a zero byte; volatile as above.
	while unsafe { s.add(n).read_volatile() } != 0 {
		n += 1;
	}
	n
}

//! `getcontext`, `setcontext`, `swapcontext` and `makecontext`.
//!
//! Only what a function call must preserve is saved, plus the argument
//! registers that `makecontext` fills in. `ucontext_t` is the kernel's type and
//! identical in both libraries; `abi/probe.c` measures the offsets used here.

use core::ffi::{c_int, c_void};

#[cfg(target_arch = "aarch64")]
mod imp {
	use super::*;
	use core::arch::naked_asm;

	pub const REGS: usize = 184;
	pub const SP: usize = 432;
	pub const PC: usize = 440;
	const PSTATE: usize = 448;
	/// Start of the extension area: a floating point record comes first.
	const FP: usize = 464;
	const VREGS: usize = FP + 16;
	const MASK: usize = 40;
	const FPSIMD_MAGIC: usize = 0x4650_8001;
	const FPSIMD_SIZE: usize = 528;

	/// Saves the caller's state into x0, using x2 to x4.
	macro_rules! save {
		() => {
			concat!(
				"str xzr, [x0, {regs}]\n",
				"stp x18, x19, [x0, {regs} + 18*8]\n",
				"stp x20, x21, [x0, {regs} + 20*8]\n",
				"stp x22, x23, [x0, {regs} + 22*8]\n",
				"stp x24, x25, [x0, {regs} + 24*8]\n",
				"stp x26, x27, [x0, {regs} + 26*8]\n",
				"stp x28, x29, [x0, {regs} + 28*8]\n",
				"mov x2, sp\n",
				"stp x30, x2, [x0, {regs} + 30*8]\n",
				"stp x30, xzr, [x0, {pc}]\n",
				"add x2, x0, {vregs}\n",
				"stp q8, q9, [x2, 8*16]\n",
				"stp q10, q11, [x2, 10*16]\n",
				"stp q12, q13, [x2, 12*16]\n",
				"stp q14, q15, [x2, 14*16]\n",
				"add x2, x0, {fp}\n",
				"movz w3, {magic_lo}\n",
				"movk w3, {magic_hi}, lsl 16\n",
				"mov w4, {size}\n",
				"stp w3, w4, [x2]\n",
				"mrs x3, fpsr\n",
				"mrs x4, fpcr\n",
				"stp w3, w4, [x2, 8]\n",
				"str xzr, [x2, {size}]\nstr xzr, [x2, {size} + 8]\n",
			)
		};
	}

	/// rt_sigprocmask(SIG_SETMASK, x1, x2, 8); falls through on success.
	macro_rules! sigmask {
		() => {
			"mov x0, #2\nmov x3, #8\nmov x8, #135\nsvc #0\n"
		};
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	unsafe extern "C" fn getcontext(_: *mut c_void) -> c_int {
		naked_asm!(
			save!(),
			"add x2, x0, {mask}",
			"mov x1, xzr",
			sigmask!(),
			"cbnz x0, 1f",
			"ret",
			"1: b {fail}",
			regs = const REGS, pc = const PC, vregs = const VREGS, fp = const FP, mask = const MASK,
			magic_lo = const FPSIMD_MAGIC & 0xffff, magic_hi = const FPSIMD_MAGIC >> 16, size = const FPSIMD_SIZE,
			fail = sym fail,
		)
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	pub unsafe extern "C" fn setcontext(_: *const c_void) -> c_int {
		naked_asm!(
			"mov x9, x0",
			"add x1, x9, {mask}",
			"mov x2, xzr",
			sigmask!(),
			"cbnz x0, 1f",
			"add x2, x9, {vregs}",
			"ldp q8, q9, [x2, 8*16]",
			"ldp q10, q11, [x2, 10*16]",
			"ldp q12, q13, [x2, 12*16]",
			"ldp q14, q15, [x2, 14*16]",
			"add x2, x9, {fp}",
			"ldp w3, w4, [x2, 8]",
			"msr fpsr, x3",
			"msr fpcr, x4",
			"ldp x18, x19, [x9, {regs} + 18*8]",
			"ldp x20, x21, [x9, {regs} + 20*8]",
			"ldp x22, x23, [x9, {regs} + 22*8]",
			"ldp x24, x25, [x9, {regs} + 24*8]",
			"ldp x26, x27, [x9, {regs} + 26*8]",
			"ldp x28, x29, [x9, {regs} + 28*8]",
			"ldp x30, x2, [x9, {regs} + 30*8]",
			"mov sp, x2",
			"ldr x16, [x9, {pc}]",
			"ldp x2, x3, [x9, {regs} + 2*8]",
			"ldp x4, x5, [x9, {regs} + 4*8]",
			"ldp x6, x7, [x9, {regs} + 6*8]",
			"ldp x0, x1, [x9, {regs}]",
			"br x16",
			"1: b {fail}",
			regs = const REGS, pc = const PC, vregs = const VREGS, fp = const FP, mask = const MASK,
			fail = sym fail,
		)
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	unsafe extern "C" fn swapcontext(_: *mut c_void, _: *const c_void) -> c_int {
		naked_asm!(
			save!(),
			"mov x10, x1",
			"add x2, x0, {mask}",
			"add x1, x1, {mask}",
			sigmask!(),
			"cbnz x0, 1f",
			"mov x0, x10",
			// The mask is set already; setting it again changes nothing.
			"b {set}",
			"1: b {fail}",
			regs = const REGS, pc = const PC, vregs = const VREGS, fp = const FP, mask = const MASK,
			magic_lo = const FPSIMD_MAGIC & 0xffff, magic_hi = const FPSIMD_MAGIC >> 16, size = const FPSIMD_SIZE,
			set = sym setcontext, fail = sym fail,
		)
	}

	/// First code of a new context: x19 is the function, x20 the next context.
	#[unsafe(naked)]
	pub unsafe extern "C" fn trampoline() {
		naked_asm!("blr x19", "mov x0, x20", "b {f}", f = sym super::finished)
	}

	pub const IN_REGISTERS: usize = 8;

	pub unsafe fn prepare(u: *mut u8, sp: *mut usize, f: usize, link: usize) {
		// SAFETY: the offsets lie inside ucontext_t; checked below.
		unsafe {
			let at = |o: usize| u.add(o).cast::<usize>();
			at(REGS + 19 * 8).write(f);
			at(REGS + 20 * 8).write(link);
			at(REGS + 29 * 8).write(0);
			at(REGS + 30 * 8).write(0);
			at(SP).write(sp as usize);
			at(PC).write(trampoline as *const () as usize);
			at(PSTATE).write(0);
		}
	}
	pub unsafe fn argument(u: *mut u8, i: usize, v: usize) {
		// SAFETY: `i` is below IN_REGISTERS.
		unsafe { u.add(REGS + i * 8).cast::<usize>().write(v) }
	}
	/// Stack pointer for `n` stacked arguments below `top`.
	pub fn stack(top: usize, n: usize) -> usize {
		(top - n * 8) & !15
	}

	const _: () = assert!(crate::abi::measured("field ucontext_t.uc_sigmask") == MASK);
	const _: () = assert!(crate::abi::measured("field ucontext_t.uc_mcontext") + 8 == REGS);
	const _: () = assert!(crate::abi::measured("field mcontext_t.sp") + REGS - 8 == SP);
	const _: () = assert!(crate::abi::measured("field mcontext_t.pc") + REGS - 8 == PC);
	const _: () = assert!(crate::abi::measured("field mcontext_t.pstate") + REGS - 8 == PSTATE);
}

#[cfg(target_arch = "x86_64")]
mod imp {
	use super::*;
	use core::arch::naked_asm;

	// gregs[] in <sys/ucontext.h>: R8 to R15, RDI, RSI, RBP, RBX, RDX, RAX,
	// RCX, RSP, RIP.
	pub const REGS: usize = 40;
	const FPREGS: usize = 224;
	const MASK: usize = 296;
	const FPMEM: usize = 424;

	macro_rules! save {
		() => {
			concat!(
				"mov %rbx, {r}+11*8(%rdi)\n",
				"mov %rbp, {r}+10*8(%rdi)\n",
				"mov %r12, {r}+4*8(%rdi)\n",
				"mov %r13, {r}+5*8(%rdi)\n",
				"mov %r14, {r}+6*8(%rdi)\n",
				"mov %r15, {r}+7*8(%rdi)\n",
				"mov %rdi, {r}+8*8(%rdi)\n",
				"mov %rsi, {r}+9*8(%rdi)\n",
				"mov (%rsp), %rcx\n",
				"mov %rcx, {r}+16*8(%rdi)\n",
				"lea 8(%rsp), %rcx\n",
				"mov %rcx, {r}+15*8(%rdi)\n",
				"movq $0, {r}+13*8(%rdi)\n",
				"lea {fpmem}(%rdi), %rcx\n",
				"mov %rcx, {fpregs}(%rdi)\n",
				"fnstenv (%rcx)\n",
				"fldenv (%rcx)\n",
				"stmxcsr 24(%rcx)\n",
			)
		};
	}
	macro_rules! sigmask {
		() => {
			"mov $2, %edi\nmov $8, %r10d\nmov $14, %eax\nsyscall\n"
		};
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	unsafe extern "C" fn getcontext(_: *mut c_void) -> c_int {
		naked_asm!(
			save!(),
			"lea {mask}(%rdi), %rdx",
			"xor %esi, %esi",
			sigmask!(),
			"test %rax, %rax",
			"jnz 1f",
			"ret",
			"1: mov %rax, %rdi",
			"jmp {fail}",
			r = const REGS, fpregs = const FPREGS, fpmem = const FPMEM, mask = const MASK, fail = sym fail,
			options(att_syntax)
		)
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	pub unsafe extern "C" fn setcontext(_: *const c_void) -> c_int {
		naked_asm!(
			"mov %rdi, %r8",
			"lea {mask}(%rdi), %rsi",
			"xor %edx, %edx",
			sigmask!(),
			"test %rax, %rax",
			"jnz 1f",
			"mov {fpregs}(%r8), %rcx",
			"fldenv (%rcx)",
			"ldmxcsr 24(%rcx)",
			"mov {r}+11*8(%r8), %rbx",
			"mov {r}+10*8(%r8), %rbp",
			"mov {r}+4*8(%r8), %r12",
			"mov {r}+5*8(%r8), %r13",
			"mov {r}+6*8(%r8), %r14",
			"mov {r}+7*8(%r8), %r15",
			"mov {r}+15*8(%r8), %rsp",
			"mov {r}+16*8(%r8), %r11",
			"mov {r}+8*8(%r8), %rdi",
			"mov {r}+9*8(%r8), %rsi",
			"mov {r}+12*8(%r8), %rdx",
			"mov {r}+14*8(%r8), %rcx",
			"mov {r}+13*8(%r8), %rax",
			"mov {r}+1*8(%r8), %r9",
			"mov {r}(%r8), %r8",
			"jmp *%r11",
			"1: mov %rax, %rdi",
			"jmp {fail}",
			r = const REGS, fpregs = const FPREGS, mask = const MASK, fail = sym fail,
			options(att_syntax)
		)
	}

	#[unsafe(no_mangle)]
	#[unsafe(naked)]
	unsafe extern "C" fn swapcontext(_: *mut c_void, _: *const c_void) -> c_int {
		naked_asm!(
			save!(),
			"mov %rsi, %r8",
			"lea {mask}(%rdi), %rdx",
			"lea {mask}(%rsi), %rsi",
			sigmask!(),
			"test %rax, %rax",
			"jnz 1f",
			"mov %r8, %rdi",
			"jmp {set}",
			"1: mov %rax, %rdi",
			"jmp {fail}",
			r = const REGS, fpregs = const FPREGS, fpmem = const FPMEM, mask = const MASK,
			set = sym setcontext, fail = sym fail,
			options(att_syntax)
		)
	}

	/// First code of a new context: rbx is the function, r12 the next context.
	#[unsafe(naked)]
	pub unsafe extern "C" fn trampoline() {
		naked_asm!("call *%rbx", "mov %r12, %rdi", "and $-16, %rsp", "call {f}", f = sym super::finished, options(att_syntax))
	}

	pub const IN_REGISTERS: usize = 6;

	pub unsafe fn prepare(u: *mut u8, sp: *mut usize, f: usize, link: usize) {
		// SAFETY: the offsets lie inside ucontext_t; checked below.
		unsafe {
			let at = |i: usize| u.add(REGS + i * 8).cast::<usize>();
			at(11).write(f);
			at(4).write(link);
			at(10).write(0);
			at(13).write(0);
			at(15).write(sp as usize);
			at(16).write(trampoline as *const () as usize);
		}
	}
	pub unsafe fn argument(u: *mut u8, i: usize, v: usize) {
		// rdi, rsi, rdx, rcx, r8, r9
		const SLOT: [usize; 6] = [8, 9, 12, 14, 0, 1];
		// SAFETY: `i` is below IN_REGISTERS.
		unsafe { u.add(REGS + SLOT[i] * 8).cast::<usize>().write(v) }
	}
	pub fn stack(top: usize, n: usize) -> usize {
		(top - n * 8) & !15
	}

	const _: () = assert!(crate::abi::measured("field ucontext_t.uc_sigmask") == MASK);
	const _: () = assert!(crate::abi::measured("field ucontext_t.uc_mcontext") == REGS);
}

/// Turns the kernel's negative result into errno and -1.
unsafe extern "C" fn fail(r: isize) -> c_int {
	crate::util::fail(-r as c_int)
}

/// The function of a context has returned.
unsafe extern "C" fn finished(link: *const c_void) -> ! {
	// SAFETY: `link` is null or a context the program saved.
	unsafe {
		if !link.is_null() {
			imp::setcontext(link);
		}
		// Without a successor the thread ends; for the main thread that ends
		// the process.
		if crate::musl::gettid() == crate::musl::getpid() {
			crate::start::exit(0)
		}
		crate::threads::pthread_exit(core::ptr::null_mut())
	}
}

/// `argc` counts int arguments, but like glibc we pass whole registers, which
/// programs rely on to pass pointers.
#[unsafe(no_mangle)]
unsafe extern "C" fn makecontext(u: *mut c_void, f: unsafe extern "C" fn(), argc: c_int, mut ap: ...) {
	let u = u.cast::<u8>();
	let n = argc.max(0) as usize;
	// SAFETY: uc_link and uc_stack come right after the flags; the caller has
	// set them and passes `argc` arguments.
	unsafe {
		let link = u.add(8).cast::<usize>().read();
		let base = u.add(16).cast::<usize>().read();
		let size = u.add(32).cast::<usize>().read();
		let sp = imp::stack(base + size, n.saturating_sub(imp::IN_REGISTERS)) as *mut usize;
		imp::prepare(u, sp, f as usize, link);
		for i in 0..n {
			let v = ap.next_arg::<usize>();
			if i < imp::IN_REGISTERS {
				imp::argument(u, i, v);
			} else {
				sp.add(i - imp::IN_REGISTERS).write(v);
			}
		}
	}
}

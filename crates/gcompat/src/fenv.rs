//! Floating-point traps. Most 64-bit ARM processors have none and then report
//! that the enable bits did not stick, which is a -1 for the caller.

use core::arch::asm;
use core::ffi::c_int;

#[cfg(target_arch = "aarch64")]
mod imp {
	use super::*;
	/// FE_INVALID, DIVBYZERO, OVERFLOW, UNDERFLOW, INEXACT; the enable bits have
	/// the same order from bit 8 on.
	pub const ALL: c_int = 0x1f;

	pub fn get() -> c_int {
		let v: u64;
		// SAFETY: reads a control register.
		unsafe { asm!("mrs {}, fpcr", out(reg) v, options(nomem, nostack)) };
		(v >> 8) as c_int & ALL
	}
	pub fn set(on: c_int) {
		// SAFETY: changes the trap bits only, which the caller asked for.
		unsafe {
			asm!(
				"mrs {t}, fpcr",
				"bic {t}, {t}, #0x1f00",
				"orr {t}, {t}, {on}",
				"msr fpcr, {t}",
				t = out(reg) _,
				on = in(reg) (on as u64) << 8,
				options(nomem, nostack)
			)
		}
	}
}

#[cfg(target_arch = "x86_64")]
mod imp {
	use super::*;
	pub const ALL: c_int = 0x3d;

	/// Both units mask an exception with a one bit: x87 from bit 0 and SSE from
	/// bit 7 on. glibc reports the x87 ones.
	pub fn get() -> c_int {
		let mut control = 0u16;
		// SAFETY: stores the control word in the given variable.
		unsafe { asm!("fnstcw [{}]", in(reg) &mut control, options(nostack)) };
		!control as c_int & ALL
	}
	pub fn set(on: c_int) {
		let (mut control, mut sse) = (0u16, 0u32);
		// SAFETY: changes the mask bits only, which the caller asked for.
		unsafe {
			asm!("fnstcw [{}]", in(reg) &mut control, options(nostack));
			control = control & !(ALL as u16) | (!on & ALL) as u16;
			asm!("fldcw [{}]", in(reg) &control, options(nostack));
			asm!("stmxcsr [{}]", in(reg) &mut sse, options(nostack));
			sse = sse & !((ALL as u32) << 7) | ((!on & ALL) as u32) << 7;
			asm!("ldmxcsr [{}]", in(reg) &sse, options(nostack));
		}
	}
}

#[unsafe(no_mangle)]
extern "C" fn fegetexcept() -> c_int {
	imp::get()
}

/// Returns the traps that were on before, or -1.
#[unsafe(no_mangle)]
extern "C" fn feenableexcept(e: c_int) -> c_int {
	let old = imp::get();
	let new = old | e & imp::ALL;
	imp::set(new);
	if imp::get() == new { old } else { -1 }
}

#[unsafe(no_mangle)]
extern "C" fn fedisableexcept(e: c_int) -> c_int {
	let old = imp::get();
	imp::set(old & !e);
	old
}

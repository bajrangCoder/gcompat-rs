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

// ---- C23: modes and single flags -------------------------------------------------

/// `femode_t`: everything of the environment except the raised flags.
#[cfg(target_arch = "aarch64")]
mod modes {
	use super::*;
	pub type Modes = u32;
	pub const DEFAULT: Modes = 0;

	pub fn get() -> Modes {
		let v: u64;
		// SAFETY: reads a control register.
		unsafe { asm!("mrs {}, fpcr", out(reg) v, options(nomem, nostack)) };
		v as u32
	}
	pub fn set(m: Modes) {
		// SAFETY: the caller asked for these modes.
		unsafe { asm!("msr fpcr, {}", in(reg) m as u64, options(nomem, nostack)) };
	}
	pub fn raise(e: c_int) {
		// SAFETY: sets status bits, which never traps.
		unsafe {
			asm!("mrs {t}, fpsr", "orr {t}, {t}, {e}", "msr fpsr, {t}", t = out(reg) _, e = in(reg) (e & imp::ALL) as u64, options(nomem, nostack))
		}
	}
}

#[cfg(target_arch = "x86_64")]
mod modes {
	use super::*;
	#[repr(C)]
	#[derive(Clone, Copy)]
	pub struct Modes {
		control: u16,
		reserved: u16,
		sse: u32,
	}
	pub const DEFAULT: Modes = Modes { control: 0x37f, reserved: 0, sse: 0x1f80 };
	const FLAGS: u32 = 0x3f;

	fn sse() -> u32 {
		let mut v = 0u32;
		// SAFETY: stores the register in the given variable.
		unsafe { asm!("stmxcsr [{}]", in(reg) &mut v, options(nostack)) };
		v
	}
	fn set_sse(v: u32) {
		// SAFETY: only valid bits: they come from `sse` or a saved Modes.
		unsafe { asm!("ldmxcsr [{}]", in(reg) &v, options(nostack)) };
	}
	pub fn get() -> Modes {
		let mut control = 0u16;
		// SAFETY: stores the control word in the given variable.
		unsafe { asm!("fnstcw [{}]", in(reg) &mut control, options(nostack)) };
		Modes { control, reserved: 0, sse: sse() & !FLAGS }
	}
	pub fn set(m: Modes) {
		// SAFETY: the caller asked for these modes.
		unsafe { asm!("fldcw [{}]", in(reg) &m.control, options(nostack)) };
		set_sse(sse() & FLAGS | m.sse & !FLAGS);
	}
	pub fn raise(e: c_int) {
		set_sse(sse() | (e & imp::ALL) as u32);
	}
}
use modes::Modes;
crate::abi::layout! { Modes = "femode_t" {}; }

#[unsafe(no_mangle)]
unsafe extern "C" fn fegetmode(m: *mut Modes) -> c_int {
	// SAFETY: `m` is writable by contract.
	unsafe { *m = modes::get() };
	0
}

/// The address -1 is FE_DFL_MODE.
#[unsafe(no_mangle)]
unsafe extern "C" fn fesetmode(m: *const Modes) -> c_int {
	// SAFETY: any other address is valid by contract.
	modes::set(if m as usize == usize::MAX { modes::DEFAULT } else { unsafe { *m } });
	0
}

/// Sets flags without a trap.
#[unsafe(no_mangle)]
extern "C" fn fesetexcept(e: c_int) -> c_int {
	modes::raise(e);
	0
}

#[cfg(target_arch = "aarch64")]
type Flags = u32;
#[cfg(target_arch = "x86_64")]
type Flags = u16;
crate::abi::layout! { Flags = "fexcept_t" {}; }

#[unsafe(no_mangle)]
unsafe extern "C" fn fetestexceptflag(saved: *const Flags, e: c_int) -> c_int {
	// SAFETY: fegetexceptflag filled it in.
	unsafe { *saved as c_int & e & imp::ALL }
}

//! Mathematics that musl lacks, or has with less precision than the type.
//!
//! Every function exists once, as an operation on `Call`. It works on 256-bit
//! numbers (`big`) and rounds once to the format asked for, so the same code
//! serves `float`, `double`, both kinds of `long double` and `_Float128`. That is
//! accurate and small, but slow: up to some 20 microseconds a call.

mod big;
mod complex;
mod constants;
mod decimal;
mod exports;
mod ops;

use crate::{musl, util};
use big::Big;
use core::ffi::c_int;

/// A binary interchange format, seen without x87's explicit leading bit.
pub struct Format {
	/// Bits of precision, the leading one included.
	pub p: u32,
	pub exponent_bits: u32,
	/// x87 stores the leading bit; it is dropped on reading.
	pub explicit: bool,
}

pub static F32: Format = Format { p: 24, exponent_bits: 8, explicit: false };
pub static F64: Format = Format { p: 53, exponent_bits: 11, explicit: false };
pub static QUAD: Format = Format { p: 113, exponent_bits: 15, explicit: false };
#[cfg(target_arch = "x86_64")]
pub static LONG: Format = Format { p: 64, exponent_bits: 15, explicit: true };
#[cfg(target_arch = "aarch64")]
pub use QUAD as LONG;

impl Format {
	fn bias(&self) -> i64 {
		(1 << (self.exponent_bits - 1)) - 1
	}
	fn sign(&self) -> u128 {
		1 << (self.p - 1 + self.exponent_bits)
	}
	pub fn inf(&self) -> u128 {
		((1 << self.exponent_bits) - 1) << (self.p - 1)
	}
	pub fn quiet_bit(&self) -> u128 {
		1 << (self.p - 2)
	}
	/// Everything but the sign.
	pub fn size(&self, raw: u128) -> u128 {
		raw & (self.sign() - 1)
	}
	pub fn is_neg(&self, raw: u128) -> bool {
		raw & self.sign() != 0
	}
	pub fn with_sign(&self, size: u128, neg: bool) -> u128 {
		if neg { size | self.sign() } else { size }
	}
	pub fn is_nan(&self, raw: u128) -> bool {
		self.size(raw) > self.inf()
	}
	pub fn is_signaling(&self, raw: u128) -> bool {
		self.is_nan(raw) && raw & self.quiet_bit() == 0
	}

	/// # Safety
	/// `at` must point to a readable value of this format.
	pub unsafe fn load(&self, at: *const u8) -> u128 {
		// SAFETY: only as many bytes as the format has are read.
		unsafe {
			match (self.p, self.explicit) {
				(24, _) => at.cast::<u32>().read_unaligned() as u128,
				(53, _) => at.cast::<u64>().read_unaligned() as u128,
				(_, false) => at.cast::<u128>().read_unaligned(),
				(_, true) => {
					let low = at.cast::<u64>().read_unaligned();
					let high = at.add(8).cast::<u16>().read_unaligned() as u128;
					let (sign, exponent, leading) = (high >> 15, high & 0x7fff, low >> 63);
					let fraction = (low << 1 >> 1) as u128;
					let size = match (exponent, leading) {
						(0, 1) => 1 << 63 | fraction,
						// Not a number in any processor since the 387: a signaling NaN.
						(1.., 0) => self.inf() | 1,
						_ => exponent << 63 | fraction,
					};
					sign << 78 | size
				}
			}
		}
	}

	/// # Safety
	/// `at` must point to writable memory for a value of this format.
	pub unsafe fn store(&self, at: *mut u8, raw: u128) {
		// SAFETY: as in `load`.
		unsafe {
			match (self.p, self.explicit) {
				(24, _) => at.cast::<u32>().write_unaligned(raw as u32),
				(53, _) => at.cast::<u64>().write_unaligned(raw as u64),
				(_, false) => at.cast::<u128>().write_unaligned(raw),
				(_, true) => {
					let exponent = raw >> 63 & 0x7fff;
					let leading = ((exponent != 0) as u64) << 63;
					at.cast::<u64>().write_unaligned(raw as u64 & (u64::MAX >> 1) | leading);
					at.add(8).cast::<u16>().write_unaligned((raw >> 63) as u16);
				}
			}
		}
	}

	pub fn decode(&self, raw: u128) -> Val {
		let (size, neg) = (self.size(raw), self.is_neg(raw));
		if size >= self.inf() {
			return if size == self.inf() { Val::Inf(neg) } else { Val::Nan };
		}
		let fraction = size & ((1 << (self.p - 1)) - 1);
		let (m, e) = match (size >> (self.p - 1)) as i64 {
			0 => (fraction, 1),
			e => (fraction | 1 << (self.p - 1), e),
		};
		Val::Num(Big::from_u128(m).scale(e - self.bias() - self.p as i64 + 1).signed(neg))
	}

	/// Rounds to this format; the flags say what happened.
	pub fn round(&self, b: Big, mode: Mode) -> (u128, c_int) {
		if b.is_zero() {
			return (self.with_sign(0, b.neg), 0);
		}
		let lowest = 1 - self.bias();
		// The value is 1.xxx times two to this.
		let e = b.e - 1;
		let up = match mode {
			Mode::Up => !b.neg,
			Mode::Down => b.neg,
			_ => false,
		};
		// Rounds to `keep` bits: the integer and whether anything was lost.
		let cut = |keep: i64| -> (u128, bool) {
			let (int, half, rest) = if keep <= 0 {
				(0, keep == 0, keep < 0 || b.m[3] << 1 != 0 || b.m[0] | b.m[1] | b.m[2] != 0)
			} else {
				let top = (b.m[3] as u128) << 64 | b.m[2] as u128;
				let low = top << keep;
				let below = b.m[0] | b.m[1] != 0;
				(top >> (128 - keep), low >> 127 != 0, low << 1 != 0 || below)
			};
			let away = if mode == Mode::Near { half && (rest || int & 1 != 0) } else { up && (half || rest) };
			(int + away as u128, half || rest)
		};
		let (int, lost) = cut((self.p as i64).min(self.p as i64 - (lowest - e)));
		// The exponent field adds up by itself when rounding carries.
		let size = if e >= lowest { (((e - lowest).min(1 << self.exponent_bits) as u128) << (self.p - 1)) + int } else { int };
		if size >= self.inf() {
			let away = mode == Mode::Near || up;
			return (self.with_sign(if away { self.inf() } else { self.inf() - 1 }, b.neg), OVERFLOW | INEXACT);
		}
		let mut flags = if lost { INEXACT } else { 0 };
		if lost && e < lowest {
			// ARM looks at the size before rounding, x86 after.
			let after = cut(self.p as i64).0 >> self.p != 0 && e == lowest - 1;
			if !(cfg!(target_arch = "x86_64") && after) {
				flags |= UNDERFLOW;
			}
		}
		(self.with_sign(size, b.neg), flags)
	}
}

#[derive(Clone, Copy)]
pub enum Val {
	Nan,
	Inf(bool),
	Num(Big),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
	Near,
	Up,
	Down,
	Zero,
}

impl Mode {
	fn current() -> Mode {
		// SAFETY: only reads the control register.
		let m = unsafe { musl::fegetround() };
		match (m, cfg!(target_arch = "aarch64")) {
			(0x40_0000, true) | (0x800, false) => Mode::Up,
			(0x80_0000, true) | (0x400, false) => Mode::Down,
			(0, _) => Mode::Near,
			_ => Mode::Zero,
		}
	}
}

/// The values of <fenv.h>, which are the processor's.
macro_rules! flags {
	($($name:ident = $arm:literal, $x86:literal;)*) => {$(
		pub const $name: c_int = if cfg!(target_arch = "aarch64") { $arm } else { $x86 };
	)*};
}
flags! {
	INVALID = 1, 1;
	DIVBYZERO = 2, 4;
	OVERFLOW = 4, 8;
	UNDERFLOW = 8, 16;
	INEXACT = 16, 32;
}

pub fn raise(flags: c_int) {
	if flags != 0 {
		// SAFETY: sets status bits only.
		unsafe { musl::feraiseexcept(flags) };
	}
}

const EDOM: c_int = 33;
const ERANGE: c_int = 34;

/// One call: the arguments as they came, and the results.
pub struct Call {
	/// Format of the arguments.
	pub f: &'static Format,
	/// Format of the result.
	pub to: &'static Format,
	pub a: [u128; 3],
	/// The first two integer or pointer arguments.
	pub i: i64,
	pub j: i64,
	pub out: [u128; 2],
	/// Result of functions that return an integer.
	pub int: i64,
}

impl Call {
	pub fn val(&self, n: usize) -> Val {
		self.f.decode(self.a[n])
	}

	/// Passes a NaN among the first `n` arguments on.
	pub fn nan(&mut self, n: usize) -> bool {
		let all = &self.a[..n];
		let Some(&v) = all.iter().find(|v| self.f.is_signaling(**v)).or(all.iter().find(|v| self.f.is_nan(**v))) else { return false };
		if self.f.is_signaling(v) {
			raise(INVALID);
		}
		self.out[0] = self.convert_nan(v);
		true
	}

	/// The quiet form of a NaN in the format of the result.
	pub fn convert_nan(&self, v: u128) -> u128 {
		let fraction = self.f.size(v) & !self.f.inf();
		let (from, to) = (self.f.p, self.to.p);
		let fraction = if from >= to { fraction >> (from - to) } else { fraction << (to - from) };
		self.to.with_sign(self.to.inf() | self.to.quiet_bit() | fraction, self.f.is_neg(v))
	}

	/// The NaN the processor itself makes.
	pub fn default_nan(&self) -> u128 {
		self.to.with_sign(self.to.inf() | self.to.quiet_bit(), cfg!(target_arch = "x86_64"))
	}

	pub fn invalid(&mut self) {
		raise(INVALID);
		util::set_errno(EDOM);
		self.out[0] = self.default_nan();
	}

	pub fn pole(&mut self, neg: bool) {
		raise(DIVBYZERO);
		util::set_errno(ERANGE);
		self.inf(neg);
	}

	pub fn inf(&mut self, neg: bool) {
		self.out[0] = self.to.with_sign(self.to.inf(), neg);
	}

	pub fn zero(&mut self, neg: bool) {
		self.out[0] = self.to.with_sign(0, neg);
	}

	/// An exact value, or one with a sticky bit.
	pub fn num(&mut self, b: Big) {
		self.out[0] = self.rounded(b);
	}

	fn rounded(&self, b: Big) -> u128 {
		let (raw, flags) = self.to.round(b, Mode::current());
		raise(flags);
		if self.to.size(raw) == self.to.inf() || self.to.size(raw) == 0 && !b.is_zero() {
			util::set_errno(ERANGE);
		}
		raw
	}

	/// The result of a series.
	pub fn approx(&mut self, b: Big) {
		self.num(b.snap());
	}

	pub fn second(&mut self, b: Big) {
		self.out[1] = self.rounded(b.snap());
	}
}

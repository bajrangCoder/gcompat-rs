//! `isinf`, `isnan` and `finite` as functions. musl only has the macros.

use core::ffi::c_int;

macro_rules! classify {
	($t:ty: $($name:ident)* = $f:expr;) => {$(
		#[unsafe(no_mangle)]
		extern "C" fn $name(x: $t) -> c_int {
			$f(x)
		}
	)*};
}

/// Infinity gives the sign: 1 or -1.
macro_rules! inf {
	($t:ty) => {
		|x: $t| if x.is_infinite() { x.signum() as c_int } else { 0 }
	};
}

classify! { f64: isinf __isinf = inf!(f64); }
classify! { f32: isinff __isinff = inf!(f32); }
classify! { f64: isnan __isnan = |x: f64| x.is_nan() as c_int; }
classify! { f32: isnanf __isnanf = |x: f32| x.is_nan() as c_int; }

/// Exports functions on `long double`, which stable Rust cannot name: the asm
/// passes its bits on as two integers.
macro_rules! long_double {
	($($name:ident)* = $f:path;) => {$(
		#[unsafe(no_mangle)]
		#[unsafe(naked)]
		unsafe extern "C" fn $name() {
			#[cfg(target_arch = "aarch64")]
			core::arch::naked_asm!("fmov x0, d0", "fmov x1, v0.d[1]", "b {f}", f = sym $f);
			#[cfg(target_arch = "x86_64")]
			core::arch::naked_asm!("mov 8(%rsp), %rdi", "movzwl 16(%rsp), %esi", "jmp {f}", f = sym $f, options(att_syntax));
		}
	)*};
}

/// Splits the bits into sign, "the exponent is all ones" and "the rest is zero".
fn split(low: u64, high: u64) -> (bool, bool, bool) {
	if cfg!(target_arch = "aarch64") {
		// IEEE binary128: 1 sign, 15 exponent and 112 fraction bits.
		(high >> 63 != 0, high >> 48 & 0x7fff == 0x7fff, high << 16 == 0 && low == 0)
	} else {
		// x87: the top bit of the 64-bit significand is always set.
		(high >> 15 & 1 != 0, high & 0x7fff == 0x7fff, low << 1 == 0)
	}
}

extern "C" fn inf(low: u64, high: u64) -> c_int {
	match split(low, high) {
		(negative, true, true) => 1 - 2 * negative as c_int,
		_ => 0,
	}
}

extern "C" fn nan(low: u64, high: u64) -> c_int {
	let (_, special, zero) = split(low, high);
	(special && !zero) as c_int
}

extern "C" fn finite(low: u64, high: u64) -> c_int {
	!split(low, high).1 as c_int
}

long_double! { isinfl __isinfl = inf; }
long_double! { isnanl __isnanl = nan; }
long_double! { finitel __finitel = finite; }

/// What tgamma called under -ffast-math: the size of the result, with its sign
/// apart. Observed on glibc: -1 for a negative result, else 1 or 0.
#[unsafe(no_mangle)]
unsafe extern "C" fn __gamma_r_finite(x: f64, sign: *mut c_int) -> f64 {
	// SAFETY: `sign` is writable by contract.
	unsafe {
		let r = crate::musl::tgamma(x);
		*sign = if r.is_sign_negative() { -1 } else { (x < 0.0) as c_int };
		r.abs()
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __gammaf_r_finite(x: f32, sign: *mut c_int) -> f32 {
	// SAFETY: as above. The float version keeps the sign in the result.
	unsafe {
		*sign = 1;
		crate::musl::tgammaf(x)
	}
}

// ---- Long double Bessel functions -------------------------------------------
//
// Stable Rust has no such type and musl no such functions. gfortran's runtime
// only starts when the names exist, so they exist and always fail: the result
// is NaN with errno ENOSYS.

extern "C" fn no_long_double() {
	const ENOSYS: c_int = 38;
	crate::util::set_errno(ENOSYS);
}

macro_rules! always_nan {
	($($name:ident)*) => {$(
		#[unsafe(no_mangle)]
		#[unsafe(naked)]
		unsafe extern "C" fn $name() {
			#[cfg(target_arch = "aarch64")]
			core::arch::naked_asm!(
				"stp x29, x30, [sp, #-16]!",
				"bl {f}",
				"movi v0.2d, #0",
				"mov x9, #0x7fff800000000000",
				"ins v0.d[1], x9",
				"ldp x29, x30, [sp], #16",
				"ret",
				f = sym no_long_double
			);
			#[cfg(target_arch = "x86_64")]
			core::arch::naked_asm!(
				"sub $8, %rsp",
				"call {f}",
				"add $8, %rsp",
				"fldz",
				"fldz",
				"fdivrp",
				"ret",
				f = sym no_long_double,
				options(att_syntax)
			);
		}
	)*};
}

always_nan! { j0l j1l jnl y0l y1l ynl __j0l_finite __j1l_finite __jnl_finite __y0l_finite __y1l_finite __ynl_finite }

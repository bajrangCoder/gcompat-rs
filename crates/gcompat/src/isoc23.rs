//! `strtol` and friends for programs compiled as C23, where base 2 and base 0
//! accept a `0b` prefix.

use crate::{musl, util};
use core::ffi::{c_char, c_int, c_long, c_ulong, c_void};

const ERANGE: c_int = 34;

/// One character of a narrow or wide string.
trait Char: Copy {
	fn ascii(self) -> u8;
}
impl Char for c_char {
	// c_char is u8 on ARM and i8 on x86.
	#[allow(clippy::unnecessary_cast)]
	fn ascii(self) -> u8 {
		self as u8
	}
}
impl Char for i32 {
	fn ascii(self) -> u8 {
		u8::try_from(self).unwrap_or(0xff)
	}
}

/// For a number that starts with 0b and a binary digit: whether it is negative,
/// its magnitude (`None` on overflow) and where it ends.
unsafe fn binary<C: Char>(s: *const C, base: c_int) -> Option<(bool, Option<u64>, *const C)> {
	if base != 0 && base != 2 {
		return None;
	}
	// SAFETY: every step first looks at the character before it, so none goes
	// past the terminator.
	unsafe {
		let mut p = s;
		while matches!((*p).ascii(), b' ' | b'\t'..=b'\r') {
			p = p.add(1);
		}
		let negative = (*p).ascii() == b'-';
		if negative || (*p).ascii() == b'+' {
			p = p.add(1);
		}
		if (*p).ascii() != b'0' || !matches!((*p.add(1)).ascii(), b'b' | b'B') || !matches!((*p.add(2)).ascii(), b'0' | b'1') {
			return None;
		}
		p = p.add(2);
		let mut v = Some(0u64);
		while let d @ (b'0' | b'1') = (*p).ascii() {
			v = v.filter(|v| v >> 63 == 0).map(|v| v << 1 | (d - b'0') as u64);
			p = p.add(1);
		}
		Some((negative, v, p))
	}
}

fn signed(negative: bool, v: Option<u64>) -> i64 {
	let limit = i64::MAX as u64 + negative as u64;
	match v.filter(|&v| v <= limit) {
		Some(v) if negative => (v as i64).wrapping_neg(),
		Some(v) => v as i64,
		None => {
			util::set_errno(ERANGE);
			if negative { i64::MIN } else { i64::MAX }
		}
	}
}

fn unsigned(negative: bool, v: Option<u64>) -> u64 {
	match v {
		Some(v) if negative => v.wrapping_neg(),
		Some(v) => v,
		None => {
			util::set_errno(ERANGE);
			u64::MAX
		}
	}
}

macro_rules! strto {
	($($c:ty, $r:ty, $conv:ident, $musl:ident: $($name:ident)* ; $($locale:ident)* .)*) => {$($(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(s: *const $c, end: *mut *mut $c, base: c_int) -> $r {
			// SAFETY: `s` is terminated; `end` is null or writable.
			unsafe {
				let Some((negative, v, p)) = binary(s, base) else { return musl::$musl(s, end, base) };
				if !end.is_null() {
					*end = p.cast_mut();
				}
				$conv(negative, v) as $r
			}
		}
	)*
	$(
		/// Digits do not depend on the locale.
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $locale(s: *const $c, end: *mut *mut $c, base: c_int, _: *mut c_void) -> $r {
			// SAFETY: as above.
			unsafe {
				let Some((negative, v, p)) = binary(s, base) else { return musl::$musl(s, end, base) };
				if !end.is_null() {
					*end = p.cast_mut();
				}
				$conv(negative, v) as $r
			}
		}
	)*)*};
}

// long, long long and intmax_t are all 64 bits wide on our ports.
strto! {
	c_char, c_long, signed, strtol: __isoc23_strtol __isoc23_strtoll __isoc23_strtoimax; __isoc23_strtol_l __isoc23_strtoll_l.
	c_char, c_ulong, unsigned, strtoul: __isoc23_strtoul __isoc23_strtoull __isoc23_strtoumax; __isoc23_strtoul_l __isoc23_strtoull_l.
	i32, c_long, signed, wcstol: __isoc23_wcstol __isoc23_wcstoll __isoc23_wcstoimax; __isoc23_wcstol_l __isoc23_wcstoll_l.
	i32, c_ulong, unsigned, wcstoul: __isoc23_wcstoul __isoc23_wcstoull __isoc23_wcstoumax; __isoc23_wcstoul_l __isoc23_wcstoull_l.
}

// Before C23, <stdlib.h> inlines could call these with a flag for grouping.
macro_rules! internal {
	($($name:ident = $f:ident($($a:ident: $t:ty),*) -> $r:ty;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t,)* _group: c_int) -> $r {
			// SAFETY: passed on to the caller. musl has no digit grouping.
			unsafe { musl::$f($($a),*) }
		}
	)*};
}
internal! {
	__wcstol_internal = wcstol(s: *const i32, e: *mut *mut i32, b: c_int) -> c_long;
	__wcstoll_internal = wcstol(s: *const i32, e: *mut *mut i32, b: c_int) -> c_long;
	__wcstoul_internal = wcstoul(s: *const i32, e: *mut *mut i32, b: c_int) -> c_ulong;
	__wcstoull_internal = wcstoul(s: *const i32, e: *mut *mut i32, b: c_int) -> c_ulong;
	__strtod_internal = strtod(s: *const c_char, e: *mut *mut c_char) -> f64;
	__strtof_internal = strtof(s: *const c_char, e: *mut *mut c_char) -> f32;
	__wcstod_internal = wcstod(s: *const i32, e: *mut *mut i32) -> f64;
	__wcstof_internal = wcstof(s: *const i32, e: *mut *mut i32) -> f32;
}

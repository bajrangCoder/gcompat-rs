//! C23's <stdbit.h>. glibc exports a function per type; the type-generic
//! macros of the header use them when the compiler offers nothing better.

use core::ffi::{c_uchar, c_uint, c_ulong, c_ulonglong, c_ushort};

macro_rules! bits {
	($t:ty: $lz:ident $lo:ident $tz:ident $to:ident $flz:ident $flo:ident $ftz:ident $fto:ident
		$cz:ident $co:ident $sb:ident $w:ident $f:ident $c:ident) => {
		#[unsafe(no_mangle)]
		extern "C" fn $lz(x: $t) -> c_uint {
			x.leading_zeros()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $lo(x: $t) -> c_uint {
			x.leading_ones()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $tz(x: $t) -> c_uint {
			x.trailing_zeros()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $to(x: $t) -> c_uint {
			x.trailing_ones()
		}
		/// Positions count from 1, from the most significant bit; 0 is "none".
		#[unsafe(no_mangle)]
		extern "C" fn $flz(x: $t) -> c_uint {
			if x == <$t>::MAX { 0 } else { x.leading_ones() + 1 }
		}
		#[unsafe(no_mangle)]
		extern "C" fn $flo(x: $t) -> c_uint {
			if x == 0 { 0 } else { x.leading_zeros() + 1 }
		}
		#[unsafe(no_mangle)]
		extern "C" fn $ftz(x: $t) -> c_uint {
			if x == <$t>::MAX { 0 } else { x.trailing_ones() + 1 }
		}
		#[unsafe(no_mangle)]
		extern "C" fn $fto(x: $t) -> c_uint {
			if x == 0 { 0 } else { x.trailing_zeros() + 1 }
		}
		#[unsafe(no_mangle)]
		extern "C" fn $cz(x: $t) -> c_uint {
			x.count_zeros()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $co(x: $t) -> c_uint {
			x.count_ones()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $sb(x: $t) -> bool {
			x.is_power_of_two()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $w(x: $t) -> c_uint {
			<$t>::BITS - x.leading_zeros()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $f(x: $t) -> $t {
			if x == 0 { 0 } else { 1 << x.ilog2() }
		}
		/// Zero when the result does not fit.
		#[unsafe(no_mangle)]
		extern "C" fn $c(x: $t) -> $t {
			x.checked_next_power_of_two().unwrap_or(0)
		}
	};
}

bits!(c_uchar: stdc_leading_zeros_uc stdc_leading_ones_uc stdc_trailing_zeros_uc stdc_trailing_ones_uc
	stdc_first_leading_zero_uc stdc_first_leading_one_uc stdc_first_trailing_zero_uc stdc_first_trailing_one_uc
	stdc_count_zeros_uc stdc_count_ones_uc stdc_has_single_bit_uc stdc_bit_width_uc stdc_bit_floor_uc stdc_bit_ceil_uc);
bits!(c_ushort: stdc_leading_zeros_us stdc_leading_ones_us stdc_trailing_zeros_us stdc_trailing_ones_us
	stdc_first_leading_zero_us stdc_first_leading_one_us stdc_first_trailing_zero_us stdc_first_trailing_one_us
	stdc_count_zeros_us stdc_count_ones_us stdc_has_single_bit_us stdc_bit_width_us stdc_bit_floor_us stdc_bit_ceil_us);
bits!(c_uint: stdc_leading_zeros_ui stdc_leading_ones_ui stdc_trailing_zeros_ui stdc_trailing_ones_ui
	stdc_first_leading_zero_ui stdc_first_leading_one_ui stdc_first_trailing_zero_ui stdc_first_trailing_one_ui
	stdc_count_zeros_ui stdc_count_ones_ui stdc_has_single_bit_ui stdc_bit_width_ui stdc_bit_floor_ui stdc_bit_ceil_ui);
bits!(c_ulong: stdc_leading_zeros_ul stdc_leading_ones_ul stdc_trailing_zeros_ul stdc_trailing_ones_ul
	stdc_first_leading_zero_ul stdc_first_leading_one_ul stdc_first_trailing_zero_ul stdc_first_trailing_one_ul
	stdc_count_zeros_ul stdc_count_ones_ul stdc_has_single_bit_ul stdc_bit_width_ul stdc_bit_floor_ul stdc_bit_ceil_ul);
bits!(c_ulonglong: stdc_leading_zeros_ull stdc_leading_ones_ull stdc_trailing_zeros_ull stdc_trailing_ones_ull
	stdc_first_leading_zero_ull stdc_first_leading_one_ull stdc_first_trailing_zero_ull stdc_first_trailing_one_ull
	stdc_count_zeros_ull stdc_count_ones_ull stdc_has_single_bit_ull stdc_bit_width_ull stdc_bit_floor_ull stdc_bit_ceil_ull);

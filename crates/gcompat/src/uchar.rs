//! C23's `mbrtoc8` and `c8rtomb`.
//!
//! `mbstate_t` has two words. musl uses the first for an unfinished multibyte
//! character; the second holds our own bytes, so the two never mix.

use crate::{musl, util};
use core::ffi::{c_char, c_uint};

const EILSEQ: core::ffi::c_int = 84;
const ERROR: usize = usize::MAX;
/// The result when a byte comes from an earlier call.
const PENDING: usize = -3isize as usize;

#[repr(C)]
struct State {
	musl: c_uint,
	/// Up to three bytes, the next one lowest, and their number in the top byte.
	ours: c_uint,
}
crate::abi::layout! { State = "mbstate_t" {}; }

#[unsafe(no_mangle)]
unsafe extern "C" fn mbrtoc8(out: *mut u8, s: *const c_char, n: usize, st: *mut State) -> usize {
	static mut OWN: State = State { musl: 0, ours: 0 };
	// SAFETY: the pointers are the caller's; without a state the function is
	// documented to share one, as in mbrtowc.
	unsafe {
		let st = &mut *if st.is_null() { &raw mut OWN } else { st };
		if s.is_null() {
			st.ours = 0;
			return musl::mbrtowc(core::ptr::null_mut(), core::ptr::null(), 0, (&raw mut st.musl).cast());
		}
		let left = st.ours >> 24;
		if left > 0 {
			if !out.is_null() {
				*out = st.ours as u8;
			}
			st.ours = if left == 1 { 0 } else { (left - 1) << 24 | (st.ours & 0xff_ffff) >> 8 };
			return PENDING;
		}
		let mut wide = 0;
		let r = musl::mbrtowc(&mut wide, s, n, (&raw mut st.musl).cast());
		if r > n {
			return r;
		}
		// musl's C locale maps bytes above 127 to values that are no characters.
		let Some(c) = char::from_u32(wide as u32) else {
			util::set_errno(EILSEQ);
			return ERROR;
		};
		let mut b = [0; 4];
		let b = c.encode_utf8(&mut b).as_bytes();
		if !out.is_null() {
			*out = b[0];
		}
		let rest = b[1..].iter().rev().fold(0, |v, &x| v << 8 | x as c_uint);
		st.ours = if b.len() == 1 { 0 } else { (b.len() as c_uint - 1) << 24 | rest };
		r
	}
}

/// Collects the bytes of one character and writes it when it is complete.
#[unsafe(no_mangle)]
unsafe extern "C" fn c8rtomb(out: *mut c_char, c: u8, st: *mut State) -> usize {
	static mut OWN: State = State { musl: 0, ours: 0 };
	// SAFETY: as above.
	unsafe {
		let st = &mut *if st.is_null() { &raw mut OWN } else { st };
		if out.is_null() {
			st.ours = 0;
			return 1;
		}
		let have = (st.ours >> 24) as usize;
		let mut b = [0u8; 4];
		for (i, slot) in b.iter_mut().enumerate().take(have) {
			*slot = (st.ours >> (8 * i)) as u8;
		}
		b[have] = c;
		match core::str::from_utf8(&b[..have + 1]) {
			Ok(s) => {
				st.ours = 0;
				let c = s.chars().next().unwrap_or('\0');
				musl::wcrtomb(out, c as i32, (&raw mut st.musl).cast())
			}
			// A valid beginning.
			Err(e) if e.error_len().is_none() => {
				st.ours = (have as c_uint + 1) << 24 | b[..3].iter().rev().fold(0, |v, &x| v << 8 | x as c_uint);
				0
			}
			Err(_) => {
				util::set_errno(EILSEQ);
				ERROR
			}
		}
	}
}

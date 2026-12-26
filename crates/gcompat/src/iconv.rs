//! `iconv` with glibc's treatment of characters the target cannot hold.
//!
//! musl always writes `*` for them. glibc stops with EILSEQ, unless the target
//! name ends in `//TRANSLIT` (write something similar) or `//IGNORE` (leave it
//! out). We keep musl's converters and handle that one step ourselves.

use crate::caller::{is_glibc, with_caller};
use crate::next::next;
use crate::util::{self, bytes};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_void};

type Cd = *mut c_void;
type OpenFn = unsafe extern "C" fn(*const c_char, *const c_char) -> Cd;
type IconvFn = unsafe extern "C" fn(Cd, *mut *mut u8, *mut usize, *mut *mut u8, *mut usize) -> usize;
type CloseFn = unsafe extern "C" fn(Cd) -> c_int;

const ERROR: usize = usize::MAX;
const E2BIG: c_int = 7;
const EILSEQ: c_int = 84;

struct Converter {
	/// Source to target in one go, for text that needs no special treatment.
	direct: Cd,
	/// Source to UTF-32 and UTF-32 to target, for one character at a time.
	decode: Cd,
	encode: Cd,
	translit: bool,
	ignore: bool,
	/// Something was left out since the last reset.
	dropped: bool,
}

/// musl's descriptors are odd numbers or aligned pointers; ours are pointers
/// with bit 1 set.
const TAG: usize = 2;

fn ours(cd: Cd) -> Option<*mut Converter> {
	(cd as usize & 3 == TAG).then_some((cd as usize & !3) as *mut Converter)
}

/// Splits `NAME//TRANSLIT//IGNORE` into the name and the two switches.
fn suffixes(name: &[u8]) -> (Vec<u8>, bool, bool) {
	let end = name.windows(2).position(|w| w == b"//").unwrap_or(name.len());
	let (mut translit, mut ignore) = (false, false);
	for s in name[end..].split(|&c| c == b'/' || c == b',') {
		translit |= s.eq_ignore_ascii_case(b"TRANSLIT");
		ignore |= s.eq_ignore_ascii_case(b"IGNORE");
	}
	let mut v = name[..end].to_vec();
	v.push(0);
	(v, translit, ignore)
}

unsafe extern "C" fn open_for(to: *const c_char, from: *const c_char, caller: usize) -> Cd {
	const UTF32: *const c_char = c"UTF-32LE".as_ptr();
	let failed = ERROR as Cd;
	let open = next!(iconv_open: OpenFn);
	// SAFETY: both names are C strings.
	unsafe {
		if !is_glibc(caller) {
			return open(to, from);
		}
		let (to, translit, ignore) = suffixes(bytes(to));
		let (from, _, _) = suffixes(bytes(from));
		let (to, from) = (to.as_ptr().cast(), from.as_ptr().cast());
		let direct = open(to, from);
		if direct == failed {
			return failed;
		}
		let decode = open(UTF32, from);
		let encode = open(to, UTF32);
		if decode == failed || encode == failed {
			// musl cannot take the character apart; use it as it is.
			return direct;
		}
		let c = Box::new(Converter { direct, decode, encode, translit, ignore, dropped: false });
		(Box::into_raw(c) as usize | TAG) as Cd
	}
}
with_caller!(iconv_open, 2, crate::iconv::open_for);

#[unsafe(no_mangle)]
unsafe extern "C" fn iconv_close(cd: Cd) -> c_int {
	let close = next!(iconv_close: CloseFn);
	// SAFETY: `cd` came from iconv_open; ours is freed once.
	unsafe {
		match ours(cd) {
			None => close(cd),
			Some(c) => {
				let c = Box::from_raw(c);
				close(c.decode);
				close(c.encode);
				close(c.direct)
			}
		}
	}
}

/// Similar text for characters that many character sets lack. Written for this
/// project; the test compares it with glibc's C locale.
fn similar(c: u32) -> Option<&'static str> {
	Some(match c {
		0xa0 | 0x2000..=0x200a | 0x202f | 0x205f => " ",
		0xab => "<<",
		0xbb => ">>",
		0xa9 => "(C)",
		0xae => "(R)",
		0xad | 0x2010..=0x2015 | 0x2212 => "-",
		0xc6 => "AE",
		0xdf => "ss",
		0xe6 => "ae",
		0x152 => "OE",
		0x153 => "oe",
		0x2018 | 0x2019 | 0x201b | 0x2032 => "'",
		0x201a => ",",
		0x201c | 0x201d | 0x201f => "\"",
		0x201e => ",,",
		0x2022 => "o",
		0x2026 => "...",
		0x2039 => "<",
		0x203a => ">",
		0x20ac => "EUR",
		0x2122 => "TM",
		0xfb00 => "ff",
		0xfb01 => "fi",
		0xfb02 => "fl",
		0xfb03 => "ffi",
		0xfb04 => "ffl",
		_ => return None,
	})
}

#[unsafe(no_mangle)]
unsafe extern "C" fn iconv(cd: Cd, input: *mut *mut u8, left: *mut usize, out: *mut *mut u8, room: *mut usize) -> usize {
	let iconv = next!(iconv: IconvFn);
	// SAFETY: the caller passes valid pointers as described in iconv(3).
	unsafe {
		let Some(c) = ours(cd) else { return iconv(cd, input, left, out, room) };
		let c = &mut *c;
		if input.is_null() || (*input).is_null() {
			c.dropped = false;
			let none = core::ptr::null_mut();
			iconv(c.decode, none, core::ptr::null_mut(), none, core::ptr::null_mut());
			iconv(c.direct, input, left, out, room);
			return iconv(c.encode, input, left, out, room);
		}
		// Converters without state are odd numbers, and only those can repeat
		// a stretch of text.
		if c.direct as usize & 1 != 0 {
			let start = (*input, *left, *out, *room);
			let r = iconv(c.direct, input, left, out, room);
			let illegal = r == ERROR && util::errno() == EILSEQ;
			if r == 0 || (r == ERROR && !illegal) {
				// An error after a replacement hides the count, so make sure
				// that none was made before trusting the output.
				if r == 0 || !replaced(iconv, c, start, *input) {
					return r;
				}
			}
			(*input, *left, *out, *room) = start;
		}
		slowly(iconv, c, input, left, out, room)
	}
}

/// Whether converting `start..end` replaced any character.
unsafe fn replaced(iconv: IconvFn, c: &Converter, start: (*mut u8, usize, *mut u8, usize), end: *mut u8) -> bool {
	let mut buf = [0u8; 512];
	let mut p = start.0;
	// SAFETY: reads the text that was just converted, writes to `buf`.
	unsafe {
		let mut n = end as usize - p as usize;
		while n > 0 {
			let (mut o, mut room) = (buf.as_mut_ptr(), buf.len());
			match iconv(c.direct, &mut p, &mut n, &mut o, &mut room) {
				0 => return false,
				ERROR if util::errno() == E2BIG => {}
				ERROR => return true,
				_ => return true,
			}
			// E2BIG may hide a replacement as well: check this stretch alone.
			if buf[..buf.len() - room].contains(&b'*') {
				util::set_errno(E2BIG);
				return true;
			}
		}
		util::set_errno(E2BIG);
	}
	false
}

unsafe fn slowly(iconv: IconvFn, c: &mut Converter, input: *mut *mut u8, left: *mut usize, out: *mut *mut u8, room: *mut usize) -> usize {
	let mut inexact = 0;
	// SAFETY: every step stays inside the lengths the caller gave.
	unsafe {
		while *left > 0 {
			let at = (*input, *left);
			// One character; a few encodings decode a unit to two.
			let mut wide = [0u8; 8];
			let mut got = 0;
			for size in [4, 8] {
				let (mut o, mut n) = (wide.as_mut_ptr(), size);
				let r = iconv(c.decode, input, left, &mut o, &mut n);
				got = size - n;
				if got > 0 || r != ERROR {
					break;
				}
				match util::errno() {
					E2BIG => continue,
					EILSEQ if c.ignore => {
						*input = (*input).add(1);
						*left -= 1;
						c.dropped = true;
						break;
					}
					_ => return ERROR,
				}
			}
			for i in (0..got).step_by(4) {
				let ch = u32::from_le_bytes([wide[i], wide[i + 1], wide[i + 2], wide[i + 3]]);
				let encode = |ch: u32| -> Result<bool, c_int> {
					let before = (*out, *room);
					let mut b = ch.to_le_bytes();
					let (mut p, mut n) = (b.as_mut_ptr(), 4);
					match iconv(c.encode, &mut p, &mut n, out, room) {
						0 => Ok(true),
						ERROR => Err(util::errno()),
						_ => {
							(*out, *room) = before;
							Ok(false)
						}
					}
				};
				let before = (*out, *room);
				let mut result = encode(ch);
				if result == Ok(false) && c.translit {
					inexact += 1;
					for s in similar(ch).unwrap_or("?").chars() {
						result = encode(s as u32);
						if result != Ok(true) {
							break;
						}
					}
				}
				let error = match result {
					Ok(true) => continue,
					Ok(false) if c.ignore => {
						c.dropped = true;
						continue;
					}
					Ok(false) => EILSEQ,
					Err(e) => e,
				};
				(*out, *room) = before;
				(*input, *left) = at;
				util::set_errno(error);
				return ERROR;
			}
		}
		// glibc reports left-out characters once all input is used up.
		if c.dropped {
			c.dropped = false;
			util::set_errno(EILSEQ);
			return ERROR;
		}
	}
	inexact
}

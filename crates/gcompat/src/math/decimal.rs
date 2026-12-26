//! Numbers as text: `strfromd` and friends, the old `ecvt` family,
//! `printf_size`, and on x86 `strtof128`.
//!
//! Every binary number has a finite decimal expansion. `Decimal` holds all of it,
//! so rounding to the digits asked for is exact.

use super::big::Big;
use super::{F32, F64, Format, LONG, Val};
use crate::printf::{Info, LEFT, LONG_DOUBLE, SHOWSIGN, SPACE};
use crate::{musl, util};
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_void};

/// 0.d1d2d3... times ten to the `point`, without leading zeros. Zero has none.
#[derive(Clone)]
struct Decimal {
	digits: Vec<u8>,
	point: i64,
}

impl Decimal {
	/// `m` times two to the `e`.
	fn new(mut m: u128, mut e: i64) -> Decimal {
		const BASE: u64 = 1_000_000_000;
		if m == 0 {
			return Decimal { digits: Vec::new(), point: 1 };
		}
		while m & 1 == 0 {
			m >>= 1;
			e += 1;
		}
		// Groups of nine digits, the lowest first.
		let mut big: Vec<u32> = Vec::new();
		let times = |big: &mut Vec<u32>, by: u32, add: u32| {
			let mut carry = add as u64;
			for g in big.iter_mut() {
				let v = *g as u64 * by as u64 + carry;
				*g = (v % BASE) as u32;
				carry = v / BASE;
			}
			while carry != 0 {
				big.push((carry % BASE) as u32);
				carry /= BASE;
			}
		};
		for shift in (0..8).rev() {
			times(&mut big, 1 << 16, (m >> (16 * shift)) as u32 & 0xffff);
		}
		// Halving is a multiplication by five and a shift of the point.
		let (factor, step) = if e < 0 { (5u32, 12) } else { (2, 28) };
		let mut left = e.unsigned_abs();
		while left > 0 {
			let n = left.min(step);
			times(&mut big, factor.pow(n as u32), 0);
			left -= n;
		}
		let mut digits = Vec::with_capacity(big.len() * 9);
		for g in big.iter().rev() {
			let mut unit = BASE as u32 / 10;
			while unit != 0 {
				digits.push((g / unit % 10) as u8);
				unit /= 10;
			}
		}
		let zeros = digits.iter().take_while(|d| **d == 0).count();
		digits.drain(..zeros);
		let point = digits.len() as i64 + e.min(0);
		Decimal { digits, point }
	}

	fn from_big(b: &Big) -> Decimal {
		let m = (b.m[3] as u128) << 64 | b.m[2] as u128;
		Decimal::new(m, b.e - 128)
	}

	/// Rounds to `keep` digits, ties to even. True when that added a digit in
	/// front, as from 99 to 100.
	fn round(&mut self, keep: i64) -> bool {
		if keep >= self.digits.len() as i64 {
			return false;
		}
		if keep < 0 {
			self.digits.clear();
			return false;
		}
		let keep = keep as usize;
		let next = self.digits[keep];
		let rest = self.digits[keep + 1..].iter().any(|d| *d != 0);
		let odd = keep > 0 && self.digits[keep - 1] & 1 != 0;
		self.digits.truncate(keep);
		if !(next > 5 || next == 5 && (rest || odd)) {
			return false;
		}
		for d in self.digits.iter_mut().rev() {
			if *d < 9 {
				*d += 1;
				return false;
			}
			*d = 0;
		}
		self.digits.insert(0, 1);
		self.point += 1;
		true
	}

	fn digit(&self, i: i64) -> u8 {
		if i < 0 { b'0' } else { b'0' + self.digits.get(i as usize).copied().unwrap_or(0) }
	}

	/// The exponent in scientific notation.
	fn exponent(&self) -> i64 {
		if self.digits.is_empty() { 0 } else { self.point - 1 }
	}

	/// As `%.{prec}f`.
	fn fixed(&mut self, prec: i64, out: &mut Vec<u8>) {
		self.round(self.point + prec);
		if self.digits.is_empty() {
			self.point = 0;
		}
		if self.point <= 0 {
			out.push(b'0');
		}
		out.extend((0..self.point).map(|i| self.digit(i)));
		if prec > 0 {
			out.push(b'.');
			out.extend((self.point..self.point + prec).map(|i| self.digit(i)));
		}
	}

	/// As `%.{prec}e`.
	fn scientific(&mut self, prec: i64, out: &mut Vec<u8>) {
		self.round(prec + 1);
		out.push(self.digit(0));
		if prec > 0 {
			out.push(b'.');
			out.extend((1..=prec).map(|i| self.digit(i)));
		}
		out.push(b'e');
		exponent(self.exponent(), 2, out);
	}

	/// As `%.{prec}g`.
	fn general(&mut self, prec: i64, out: &mut Vec<u8>) {
		let prec = prec.max(1);
		self.round(prec);
		while self.digits.last() == Some(&0) {
			self.digits.pop();
		}
		let x = self.exponent();
		let used = (self.digits.len() as i64).max(1);
		if x < -4 || x >= prec { self.scientific(used - 1, out) } else { self.fixed((used - 1 - x).max(0), out) }
	}
}

/// A sign and at least `least` digits.
fn exponent(e: i64, least: usize, out: &mut Vec<u8>) {
	out.push(if e < 0 { b'-' } else { b'+' });
	let mut t = [b'0'; 20];
	let (mut v, mut n) = (e.unsigned_abs(), 0);
	while v != 0 || n < least {
		n += 1;
		t[20 - n] = b'0' + (v % 10) as u8;
		v /= 10;
	}
	out.extend_from_slice(&t[20 - n..]);
}

/// As `%a`. Observed on glibc: subnormal numbers keep the smallest exponent and
/// a leading zero; x87 numbers have four bits before the point; a carry does not
/// move the point.
fn hexadecimal(f: &Format, raw: u128, prec: Option<usize>, out: &mut Vec<u8>) {
	let size = f.size(raw);
	let stored = (size >> (f.p - 1)) as i64;
	let fraction = size & ((1 << (f.p - 1)) - 1);
	let bias = (1i64 << (f.exponent_bits - 1)) - 1;
	let mut m = fraction | ((stored != 0) as u128) << (f.p - 1);
	let mut e = if m == 0 { 0 } else { stored.max(1) - bias };
	// Whole digits after the point.
	let mut places = (f.p - 1).div_ceil(4) as usize;
	m <<= places as u32 * 4 - (f.p - 1);
	if f.explicit {
		places = 15;
		m >>= 1;
		if m != 0 {
			e -= 3;
		}
	}
	match prec {
		Some(p) if p < places => {
			let drop = 4 * (places - p) as u32;
			let (half, rest) = (1u128 << (drop - 1), m & ((1 << drop) - 1));
			m >>= drop;
			m += (rest > half || rest == half && m & 1 != 0) as u128;
			places = p;
		}
		None => {
			while places > 0 && m & 15 == 0 {
				m >>= 4;
				places -= 1;
			}
		}
		_ => {}
	}
	out.extend_from_slice(b"0x");
	let digit = |v: u128| b"0123456789abcdef"[v as usize & 15];
	out.push(digit(m >> (4 * places as u32)));
	let wanted = prec.unwrap_or(places);
	if wanted > 0 {
		out.push(b'.');
		out.extend((0..places).rev().map(|i| digit(m >> (4 * i as u32))));
		out.resize(out.len() + wanted - places, b'0');
	}
	out.push(b'p');
	exponent(e, 1, out);
}

/// Writes a value the way one of the conversions of printf does.
fn text(f: &Format, raw: u128, conversion: u8, prec: Option<usize>) -> Vec<u8> {
	let mut out = Vec::new();
	if f.is_neg(raw) {
		out.push(b'-');
	}
	let p = prec.map_or(6, |p| p as i64);
	match (f.decode(raw), conversion | 0x20) {
		(Val::Nan, _) => out.extend_from_slice(b"nan"),
		(Val::Inf(_), _) => out.extend_from_slice(b"inf"),
		(_, b'a') => hexadecimal(f, raw, prec, &mut out),
		(Val::Num(b), b'e') => Decimal::from_big(&b).scientific(p, &mut out),
		(Val::Num(b), b'f') => Decimal::from_big(&b).fixed(p, &mut out),
		(Val::Num(b), _) => Decimal::from_big(&b).general(p, &mut out),
	}
	if conversion.is_ascii_uppercase() {
		out.make_ascii_uppercase();
	}
	out
}

/// # Safety
/// The arguments are those of `strfromd`; `v` points to a value of format `f`.
unsafe fn from(d: *mut c_char, n: usize, format: *const c_char, f: &Format, v: *const u8) -> c_int {
	const EINVAL: c_int = 22;
	// SAFETY: as described.
	unsafe {
		// "%", perhaps "." and a precision, one conversion.
		let Some((&conversion, front)) = util::bytes(format).split_last() else { return util::fail(EINVAL) };
		let prec = match front {
			b"%" => None,
			[b'%', b'.', digits @ ..] if digits.iter().all(u8::is_ascii_digit) => {
				Some(digits.iter().fold(0usize, |v, d| v.saturating_mul(10).saturating_add((d - b'0') as usize)).min(1 << 24))
			}
			_ => return util::fail(EINVAL),
		};
		if !b"aefgAEFG".contains(&conversion) {
			return util::fail(EINVAL);
		}
		// A float prints as the double it converts to.
		let (f, raw) = if f.p == 24 { (&F64, f32::from_bits(f.load(v) as u32) as f64) } else { (f, 0.0) };
		let raw = if f.p == 53 && raw != 0.0 { raw.to_bits() as u128 } else { f.load(v) };
		let s = text(f, raw, conversion, prec);
		copy(d, n, &s);
		s.len() as c_int
	}
}

unsafe fn copy(d: *mut c_char, n: usize, s: &[u8]) {
	if n > 0 {
		let k = s.len().min(n - 1);
		// SAFETY: the caller has room for `n` bytes.
		unsafe {
			core::ptr::copy_nonoverlapping(s.as_ptr(), d.cast(), k);
			*d.add(k) = 0;
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strfromd(d: *mut c_char, n: usize, format: *const c_char, v: f64) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { from(d, n, format, &F64, (&raw const v).cast()) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strfromf(d: *mut c_char, n: usize, format: *const c_char, v: f32) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { from(d, n, format, &F32, (&raw const v).cast()) }
}

/// Exports a function whose `long double` argument, whatever its place, reaches
/// the Rust version as a pointer after the other arguments.
macro_rules! with_long {
	($name:ident, $arm:literal, $x86:literal, $imp:path) => {
		#[unsafe(no_mangle)]
		#[unsafe(naked)]
		unsafe extern "C" fn $name() {
			#[cfg(target_arch = "aarch64")]
			core::arch::naked_asm!(
				"stp x29, x30, [sp, #-32]!",
				"str q0, [sp, #16]",
				concat!("add ", $arm, ", sp, #16"),
				"bl {f}",
				"ldp x29, x30, [sp], #32",
				"ret",
				f = sym $imp
			);
			#[cfg(target_arch = "x86_64")]
			core::arch::naked_asm!(concat!("lea 8(%rsp), ", $x86), "jmp {f}", f = sym $imp, options(att_syntax));
		}
	};
}
with_long!(strfroml, "x3", "%rcx", strfroml_at);
with_long!(qecvt, "x3", "%rcx", qecvt_at);
with_long!(qfcvt, "x3", "%rcx", qfcvt_at);
with_long!(qecvt_r, "x5", "%r9", qecvt_r_at);
with_long!(qfcvt_r, "x5", "%r9", qfcvt_r_at);
with_long!(qgcvt, "x2", "%rdx", qgcvt_at);

unsafe extern "C" fn strfroml_at(d: *mut c_char, n: usize, format: *const c_char, v: *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { from(d, n, format, &LONG, v) }
}

#[cfg(target_arch = "x86_64")]
unsafe extern "C" fn strfromf128_at(d: *mut c_char, n: usize, format: *const c_char, v: *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { from(d, n, format, &super::QUAD, v) }
}

#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
#[unsafe(naked)]
unsafe extern "C" fn strfromf128() {
	core::arch::naked_asm!(
		"sub $24, %rsp",
		"movups %xmm0, (%rsp)",
		"mov %rsp, %rcx",
		"call {f}",
		"add $24, %rsp",
		"ret",
		f = sym strfromf128_at,
		options(att_syntax)
	);
}

// ---- ecvt, fcvt and gcvt --------------------------------------------------------

/// Digits beyond these say nothing about the number, and glibc leaves them out.
fn digits_of(f: &Format) -> i64 {
	match f.p {
		53 => 17,
		64 => 21,
		_ => 36,
	}
}

struct Digits {
	text: Vec<u8>,
	point: c_int,
	neg: bool,
}

fn not_finite(v: &Val) -> Option<&'static [u8]> {
	match v {
		Val::Nan => Some(b"nan"),
		Val::Inf(_) => Some(b"inf"),
		Val::Num(_) => None,
	}
}

/// `n` digits. Observed on glibc: one more when rounding adds one in front.
fn ecvt_digits(f: &Format, raw: u128, n: c_int) -> Digits {
	let v = f.decode(raw);
	let n = (n as i64).clamp(0, digits_of(f));
	if let Some(s) = not_finite(&v) {
		return if n == 0 { Digits { text: Vec::new(), point: 1, neg: false } } else { Digits { text: s.to_vec(), point: 0, neg: false } };
	}
	let Val::Num(b) = v else { unreachable!() };
	let mut d = Decimal::from_big(&b);
	let carried = n > 0 && d.round(n);
	Digits { text: (0..n + carried as i64).map(|i| d.digit(i)).collect(), point: d.point as c_int, neg: b.neg }
}

/// `n` digits after the point; a negative `n` rounds in front of it.
fn fcvt_digits(f: &Format, raw: u128, n: c_int) -> Digits {
	let v = f.decode(raw);
	if let Some(s) = not_finite(&v) {
		return Digits { text: s.to_vec(), point: 0, neg: false };
	}
	let Val::Num(b) = v else { unreachable!() };
	let mut d = Decimal::from_big(&b);
	// At least one digit stays in front of the point.
	let cut = (-(n as i64)).clamp(0, (d.point - 1).max(0));
	let n = (n as i64).clamp(0, digits_of(f));
	let zero = d.digits.is_empty();
	d.point -= cut;
	let mut text = Vec::new();
	d.fixed(n, &mut text);
	text.resize(text.len() + cut as usize, b'0');
	let mut point = text.iter().position(|c| *c == b'.').unwrap_or(text.len());
	text.retain(|c| *c != b'.');
	let mut point_at = point as c_int;
	if !zero && n > 0 && text[0] == b'0' {
		// 0.0012: only "12" counts, and the point is two places before it.
		let zeros = text.iter().take_while(|c| **c == b'0').count();
		point = zeros;
		text.drain(..zeros);
		point_at = 1 - point as c_int;
	}
	Digits { text, point: point_at, neg: b.neg }
}

/// # Safety
/// `buf` has `len` bytes, the other pointers are writable.
unsafe fn give(d: Digits, point: *mut c_int, neg: *mut c_int, buf: *mut c_char, len: usize) -> c_int {
	// SAFETY: as described.
	unsafe {
		*neg = d.neg as c_int;
		if d.text.len() >= len {
			return -1;
		}
		*point = d.point;
		copy(buf, len, &d.text);
	}
	0
}

const EINVAL: c_int = 22;
const ROOM: usize = 5000;
/// The longest results are those of fcvt with a large `long double`.
static mut SHARED: [c_char; ROOM] = [0; ROOM];

macro_rules! cvt {
	($($name:ident $r:ident $digits:ident;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(v: f64, n: c_int, point: *mut c_int, neg: *mut c_int) -> *mut c_char {
			// SAFETY: the shared buffer is what the function is documented to use.
			unsafe {
				let buf = (&raw mut SHARED).cast::<c_char>();
				give($digits(&F64, v.to_bits() as u128, n), point, neg, buf, ROOM);
				buf
			}
		}
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $r(v: f64, n: c_int, point: *mut c_int, neg: *mut c_int, buf: *mut c_char, len: usize) -> c_int {
			if buf.is_null() {
				return util::fail(EINVAL);
			}
			// SAFETY: passed on to the caller.
			unsafe { give($digits(&F64, v.to_bits() as u128, n), point, neg, buf, len) }
		}
	)*};
}
cvt! {
	ecvt ecvt_r ecvt_digits;
	fcvt fcvt_r fcvt_digits;
}

macro_rules! long_cvt {
	($($name:ident $r:ident $digits:ident;)*) => {$(
		unsafe extern "C" fn $name(n: c_int, point: *mut c_int, neg: *mut c_int, v: *const u8) -> *mut c_char {
			// SAFETY: as above; `v` points to the argument.
			unsafe {
				let buf = (&raw mut SHARED).cast::<c_char>();
				give($digits(&LONG, LONG.load(v), n), point, neg, buf, ROOM);
				buf
			}
		}
		unsafe extern "C" fn $r(n: c_int, point: *mut c_int, neg: *mut c_int, buf: *mut c_char, len: usize, v: *const u8) -> c_int {
			if buf.is_null() {
				return util::fail(EINVAL);
			}
			// SAFETY: passed on to the caller; `v` points to the argument.
			unsafe { give($digits(&LONG, LONG.load(v), n), point, neg, buf, len) }
		}
	)*};
}
long_cvt! {
	qecvt_at qecvt_r_at ecvt_digits;
	qfcvt_at qfcvt_r_at fcvt_digits;
}

unsafe extern "C" fn qgcvt_at(n: c_int, buf: *mut c_char, v: *const u8) -> *mut c_char {
	// SAFETY: the caller has room for the digits asked for.
	unsafe {
		let s = text(&LONG, LONG.load(v), b'g', Some((n as i64).clamp(0, digits_of(&LONG)) as usize));
		copy(buf, usize::MAX, &s);
	}
	buf
}

// ---- printf_size ------------------------------------------------------------------

/// A handler for `register_printf_function`: a number with a letter for its
/// size, in steps of 1000 for an upper case conversion and of 1024 otherwise.
#[unsafe(no_mangle)]
unsafe extern "C" fn printf_size(out: *mut c_void, info: *const Info, args: *const *const c_void) -> c_int {
	// SAFETY: printf passes its description of the conversion and a pointer to
	// one argument of the type that printf_size_info asked for.
	unsafe {
		let i = &*info;
		let at = (*args).cast::<u8>();
		let f = if i.flags & LONG_DOUBLE != 0 { &LONG } else { &F64 };
		let raw = f.load(at);
		let upper = (i.spec as u8).is_ascii_uppercase();
		let mut body = Vec::new();
		let v = f.decode(raw);
		let finite = not_finite(&v).is_none();
		match v {
			Val::Num(mut b) => {
				let step = Big::from_u128(if upper { 1000 } else { 1024 });
				let mut unit = 0;
				let mut size = Decimal::from_big(&b);
				// Observed on glibc: negative numbers are not scaled.
				while !b.neg && !b.less(&step) && unit < 8 {
					unit += 1;
					if upper {
						b = b.div(step);
						size.point -= 3;
					} else {
						b = b.scale(-10);
						size = Decimal::from_big(&b);
					}
				}
				size.fixed(if i.prec < 0 { 3 } else { i.prec as i64 }, &mut body);
				body.push(if upper { b" KMGTPEZY" } else { b" kmgtpezy" }[unit]);
			}
			v => body.extend_from_slice(not_finite(&v).unwrap_or(b"")),
		}
		let sign: &[u8] = match () {
			() if f.is_neg(raw) => b"-",
			() if i.flags & SHOWSIGN != 0 => b"+",
			() if i.flags & SPACE != 0 => b" ",
			() => b"",
		};
		let fill = (i.width.max(0) as usize).saturating_sub(sign.len() + body.len());
		let mut line = Vec::with_capacity(sign.len() + body.len() + fill);
		let left = i.flags & LEFT != 0;
		let zeros = i.pad == b'0' as i32 && finite && !left;
		if !left && !zeros {
			line.resize(fill, b' ');
		}
		line.extend_from_slice(sign);
		if zeros {
			line.resize(line.len() + fill, b'0');
		}
		line.extend_from_slice(&body);
		if left {
			line.resize(line.len() + fill, b' ');
		}
		if musl::fwrite(line.as_ptr().cast(), 1, line.len(), out) == line.len() { line.len() as c_int } else { -1 }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn printf_size_info(info: *const Info, n: usize, types: *mut c_int) -> c_int {
	const PA_DOUBLE: c_int = 7;
	const PA_FLAG_LONG_DOUBLE: c_int = 1 << 8;
	if n > 0 {
		// SAFETY: room for `n` types.
		unsafe { *types = PA_DOUBLE | if (*info).flags & LONG_DOUBLE != 0 { PA_FLAG_LONG_DOUBLE } else { 0 } };
	}
	1
}

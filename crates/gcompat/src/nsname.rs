//! Domain names and times in the forms of <arpa/nameser.h>: as text, as length
//! prefixed labels, and compressed in a message.

use crate::util::{self, bytes};
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_ulong};

const EINVAL: c_int = 22;
const EMSGSIZE: c_int = 90;
/// The longest name with all its length bytes, and the longest label.
const MAXCDNAME: usize = 255;
const MAXLABEL: usize = 63;
const POINTER: u8 = 0xc0;

/// Adds a label to a name in text form.
fn write_label(label: &[u8], out: &mut Vec<u8>) {
	for &c in label {
		match c {
			b'"' | b'.' | b';' | b'\\' | b'(' | b')' | b'@' | b'$' => out.extend([b'\\', c]),
			0x21..=0x7e => out.push(c),
			_ => out.extend([b'\\', b'0' + c / 100, b'0' + c / 10 % 10, b'0' + c % 10]),
		}
	}
}

/// The labels of an uncompressed name; `None` when it is not one.
fn labels(wire: &[u8]) -> Option<Vec<&[u8]>> {
	let mut out = Vec::new();
	let mut at = 0;
	loop {
		match *wire.get(at)? as usize {
			0 => return Some(out),
			n if n <= MAXLABEL => {
				out.push(wire.get(at + 1..at + 1 + n)?);
				at += n + 1;
			}
			_ => return None,
		}
	}
}

/// Without a dot at the end; the root is a dot.
pub fn to_text(wire: &[u8]) -> Option<Vec<u8>> {
	let mut out = Vec::new();
	for (i, l) in labels(wire)?.iter().enumerate() {
		if i > 0 {
			out.push(b'.');
		}
		write_label(l, &mut out);
	}
	if out.is_empty() {
		out.push(b'.');
	}
	Some(out)
}

/// The name in label form, and whether a dot ended it.
pub fn from_text(s: &[u8]) -> Option<(Vec<u8>, bool)> {
	let mut out = Vec::new();
	let mut label = Vec::new();
	let mut dotted = false;
	let mut i = 0;
	if s == b"." {
		return Some((alloc::vec![0], true));
	}
	while i < s.len() {
		dotted = false;
		match s[i] {
			b'\\' => {
				i += 1;
				match *s.get(i)? {
					d @ b'0'..=b'9' => {
						let more = s.get(i + 1..i + 3)?;
						if !more.iter().all(u8::is_ascii_digit) {
							return None;
						}
						let v = (d - b'0') as u32 * 100 + (more[0] - b'0') as u32 * 10 + (more[1] - b'0') as u32;
						label.push(u8::try_from(v).ok()?);
						i += 2;
					}
					c => label.push(c),
				}
			}
			b'.' => {
				if label.is_empty() {
					return None;
				}
				out.push(label.len() as u8);
				out.append(&mut label);
				dotted = true;
			}
			c => label.push(c),
		}
		if label.len() > MAXLABEL {
			return None;
		}
		i += 1;
	}
	if !label.is_empty() {
		out.push(label.len() as u8);
		out.append(&mut label);
	}
	out.push(0);
	(out.len() <= MAXCDNAME).then_some((out, dotted))
}

/// Follows the pointers from `at`. Returns the name and how many bytes it took
/// there.
pub fn expand(msg: &[u8], mut at: usize) -> Option<(Vec<u8>, usize)> {
	let start = at;
	let mut taken = None;
	let mut out = Vec::new();
	let mut steps = 0;
	loop {
		let n = *msg.get(at)?;
		steps += 1;
		if steps > msg.len() {
			return None;
		}
		match n & POINTER {
			0 => {
				out.extend_from_slice(msg.get(at..at + 1 + n as usize)?);
				at += 1 + n as usize;
				if out.len() > MAXCDNAME {
					return None;
				}
				if n == 0 {
					return Some((out, taken.unwrap_or(at - start)));
				}
			}
			POINTER => {
				let low = *msg.get(at + 1)?;
				taken = taken.or(Some(at + 2 - start));
				at = ((n & !POINTER) as usize) << 8 | low as usize;
			}
			_ => return None,
		}
	}
}

fn failed<T: From<i8>>() -> T {
	util::fail(EMSGSIZE)
}

/// # Safety
/// `d` has `n` bytes.
unsafe fn give(s: &[u8], d: *mut u8, n: usize) -> bool {
	if s.len() > n {
		util::set_errno(EMSGSIZE);
		return false;
	}
	// SAFETY: just checked to fit.
	unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), d, s.len()) };
	true
}

/// # Safety
/// `s` is an uncompressed name; one that is not stops the reading early.
unsafe fn wire<'a>(s: *const u8) -> &'a [u8] {
	let mut n = 0;
	// SAFETY: a name ends with a zero length.
	unsafe {
		while n <= MAXCDNAME {
			let l = *s.add(n) as usize;
			n += 1;
			if l == 0 || l > MAXLABEL {
				break;
			}
			n += l;
		}
		core::slice::from_raw_parts(s, n)
	}
}

/// # Safety
/// Both point into the same message.
unsafe fn span<'a>(from: *const u8, to: *const u8) -> &'a [u8] {
	// SAFETY: as described.
	unsafe { core::slice::from_raw_parts(from, (to as usize).saturating_sub(from as usize)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_ntop(src: *const u8, dst: *mut c_char, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some(mut t) = to_text(wire(src)) else { return failed() };
		t.push(0);
		if give(&t, dst.cast(), n) { t.len() as c_int } else { -1 }
	}
}

/// 1 for a name with a dot at the end, 0 for one without.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_pton(src: *const c_char, dst: *mut u8, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some((w, full)) = from_text(bytes(src)) else { return failed() };
		if give(&w, dst, n) { full as c_int } else { -1 }
	}
}

/// Copies a name in lower case.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_ntol(src: *const u8, dst: *mut u8, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let w = wire(src);
		if labels(w).is_none() {
			return failed();
		}
		let w = w.to_ascii_lowercase();
		if give(&w, dst, n) { w.len() as c_int } else { -1 }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_unpack(msg: *const u8, end: *const u8, src: *const u8, dst: *mut u8, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some((w, taken)) = expand(span(msg, end), (src as usize).wrapping_sub(msg as usize)) else { return failed() };
		if give(&w, dst, n) { taken as c_int } else { -1 }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_skip(at: *mut *const u8, end: *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let b = span(*at, end);
		let mut i = 0;
		loop {
			let Some(&n) = b.get(i) else { return failed() };
			i += match n & POINTER {
				0 => 1 + n as usize,
				POINTER => 2,
				_ => return failed(),
			};
			if n == 0 || n & POINTER != 0 {
				break;
			}
		}
		if i > b.len() {
			return failed();
		}
		*at = (*at).add(i);
	}
	0
}

/// Writes a name and points to an earlier one for the part they share. `names`
/// lists the message and the names in it, up to a null; `last` is its end.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_pack(src: *const u8, dst: *mut u8, n: c_int, names: *mut *const u8, last: *mut *const u8) -> c_int {
	const REACH: usize = 0x4000;
	// SAFETY: the list is null, or has `last - names` entries that point into
	// the message before `dst`.
	unsafe {
		let Some(want) = labels(wire(src)) else { return failed() };
		let msg = if names.is_null() { core::ptr::null() } else { *names };
		let mut free = names;
		let mut known = Vec::new();
		if !msg.is_null() {
			let before = span(msg, dst);
			free = names.add(1);
			while !(*free).is_null() {
				// Each label of a listed name starts a name of its own.
				let mut at = *free as usize - msg as usize;
				while let Some(&l) = before.get(at) {
					if l & POINTER == POINTER {
						let Some(&low) = before.get(at + 1) else { break };
						let to = ((l & !POINTER) as usize) << 8 | low as usize;
						if to >= at {
							break;
						}
						at = to;
						continue;
					}
					if l == 0 || at >= REACH {
						break;
					}
					if let Some((w, _)) = expand(before, at) {
						known.push((w, at));
					}
					at += 1 + l as usize;
				}
				free = free.add(1);
			}
		}
		let mut out = Vec::new();
		let mut pointed = false;
		for i in 0..want.len() {
			let mut rest = Vec::new();
			for l in &want[i..] {
				rest.push(l.len() as u8);
				rest.extend_from_slice(l);
			}
			rest.push(0);
			if let Some((_, at)) = known.iter().find(|(w, _)| w.eq_ignore_ascii_case(&rest)) {
				out.extend([POINTER | (at >> 8) as u8, *at as u8]);
				pointed = true;
				break;
			}
			out.push(want[i].len() as u8);
			out.extend_from_slice(want[i]);
		}
		if !pointed {
			out.push(0);
		}
		if !give(&out, dst, n.max(0) as usize) {
			return -1;
		}
		let new = out[0] != 0 && out[0] & POINTER == 0 && !msg.is_null() && (dst as usize - msg as usize) < REACH;
		if new && !last.is_null() && free.add(1) < last {
			*free = dst;
			*free.add(1) = core::ptr::null();
		}
		out.len() as c_int
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_compress(src: *const c_char, dst: *mut u8, n: usize, names: *mut *const u8, last: *mut *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some((w, _)) = from_text(bytes(src)) else { return failed() };
		ns_name_pack(w.as_ptr(), dst, n.min(c_int::MAX as usize) as c_int, names, last)
	}
}

/// Forgets the names from `src` on.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_name_rollback(src: *const u8, names: *mut *const u8, last: *mut *const u8) {
	// SAFETY: the list of ns_name_pack.
	unsafe {
		let mut p = names;
		while p < last && !(*p).is_null() {
			if *p >= src {
				*p = core::ptr::null();
				return;
			}
			p = p.add(1);
		}
	}
}

// ---- Comparing names ------------------------------------------------------------

/// Whether a backslash protects the last byte.
fn escaped(s: &[u8]) -> bool {
	s[..s.len() - 1].iter().rev().take_while(|c| **c == b'\\').count() % 2 != 0
}

fn undot(s: &[u8]) -> &[u8] {
	if s.last() == Some(&b'.') && !escaped(s) { &s[..s.len() - 1] } else { s }
}

/// Without any dots at the end.
fn bare(mut s: &[u8]) -> &[u8] {
	loop {
		let t = undot(s);
		if t.len() == s.len() {
			return s;
		}
		s = t;
	}
}

pub fn same_name(a: &[u8], b: &[u8]) -> bool {
	bare(a).eq_ignore_ascii_case(bare(b))
}

/// What stands before `domain` in `name`, without the dot: "" when they are the
/// same, `None` when `name` lies elsewhere.
pub fn below<'a>(name: &'a [u8], domain: &[u8]) -> Option<&'a [u8]> {
	let (name, domain) = (undot(name), undot(domain));
	if domain.is_empty() {
		return Some(name);
	}
	let at = name.len().checked_sub(domain.len())?;
	if !name[at..].eq_ignore_ascii_case(domain) {
		return None;
	}
	if at == 0 {
		return Some(b"");
	}
	(name[at - 1] == b'.' && !escaped(&name[..at])).then(|| &name[..at - 1])
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_makecanon(src: *const c_char, dst: *mut c_char, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let s = bytes(src);
		if s.len() + 2 > n {
			return failed();
		}
		let mut out = bare(s).to_vec();
		out.extend(b".\0");
		if give(&out, dst.cast(), n) { 0 } else { -1 }
	}
}

macro_rules! compare {
	($($name:ident $f:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(a: *const c_char, b: *const c_char) -> c_int {
			// SAFETY: two C strings by contract.
			let (a, b) = unsafe { (bytes(a), bytes(b)) };
			$f(a, b) as c_int
		}
	)*};
}
compare! {
	ns_samename same_name;
	ns_samedomain |a, b| below(a, b).is_some();
	ns_subdomain |a, b| below(a, b).is_some() && !same_name(a, b);
}

/// Dots, as glibc counts: an escaped one too, and without the label of a
/// wildcard.
#[unsafe(no_mangle)]
unsafe extern "C" fn __dn_count_labels(s: *const c_char) -> c_int {
	// SAFETY: a C string by contract.
	let s = unsafe { bytes(s) };
	let mut n = s.iter().filter(|c| **c == b'.').count();
	if s.first() == Some(&b'*') {
		n = n.saturating_sub(1);
	}
	(n + s.last().is_some_and(|c| *c != b'.') as usize) as c_int
}

// ---- What a name may be used for ----------------------------------------------------

fn host_label(l: &[u8]) -> bool {
	l.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn host(l: &[&[u8]]) -> bool {
	l.iter().all(|l| host_label(l)) && l.first().is_none_or(|l| l[0] != b'-')
}
fn printable(l: &[u8]) -> bool {
	l.iter().all(|c| c.is_ascii_graphic())
}

macro_rules! usable {
	($($name:ident $f:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(s: *const c_char) -> c_int {
			// SAFETY: a C string by contract.
			let Some((w, _)) = from_text(unsafe { bytes(s) }) else { return 0 };
			labels(&w).is_some_and(|l| $f(&l)) as c_int
		}
	)*};
}
usable! {
	res_hnok |l: &[&[u8]]| host(l);
	res_ownok |l: &[&[u8]]| host(if l.first() == Some(&&b"*"[..]) { &l[1..] } else { l });
	// A mailbox and a host.
	res_mailok |l: &[&[u8]]| l.is_empty() || l.len() > 1 && printable(l[0]) && l[1..].iter().all(|l| host_label(l));
	res_dnok |l: &[&[u8]]| l.iter().all(|l| printable(l));
}

// ---- Times ----------------------------------------------------------------------------

const UNITS: [(u64, u8); 5] = [(604800, b'w'), (86400, b'd'), (3600, b'h'), (60, b'm'), (1, b's')];

/// 3661 is 1h1m1s, 3600 is 1H.
pub fn ttl_text(t: u64) -> Vec<u8> {
	let mut out = Vec::new();
	let (mut left, mut parts) = (t, 0);
	for (size, unit) in UNITS {
		let n = left / size;
		left %= size;
		if n > 0 || size == 1 && parts == 0 {
			let from = out.len();
			let mut n = n;
			loop {
				out.insert(from, b'0' + (n % 10) as u8);
				n /= 10;
				if n == 0 {
					break;
				}
			}
			out.push(unit);
			parts += 1;
		}
	}
	if parts == 1 {
		out.make_ascii_uppercase();
	}
	out
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_format_ttl(t: c_ulong, dst: *mut c_char, n: usize) -> c_int {
	let mut s = ttl_text(t);
	s.push(0);
	if s.len() > n {
		return -1;
	}
	// SAFETY: just checked to fit.
	unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), dst.cast(), s.len()) };
	s.len() as c_int - 1
}

/// A plain number, or numbers that each have a unit.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_parse_ttl(src: *const c_char, out: *mut c_ulong) -> c_int {
	// SAFETY: a C string by contract.
	let s = unsafe { bytes(src) };
	let (mut total, mut n) = (0u64, None::<u64>);
	let mut units = false;
	for c in s {
		if c.is_ascii_digit() {
			n = Some(n.unwrap_or(0).wrapping_mul(10).wrapping_add((c - b'0') as u64));
			continue;
		}
		let size = UNITS.iter().find(|u| u.1 == c.to_ascii_lowercase());
		let (Some(v), Some(u)) = (n, size) else { return util::fail(EINVAL) };
		total = total.wrapping_add(v.wrapping_mul(u.0));
		units = true;
		n = None;
	}
	match (units, n) {
		(true, None) => {}
		(false, Some(v)) => total = v,
		_ => return util::fail(EINVAL),
	}
	// SAFETY: writable by contract.
	unsafe { *out = total };
	0
}

/// Seconds since 1970 of YYYYMMDDHHMMSS. An error sets `*bad`.
#[unsafe(no_mangle)]
unsafe extern "C" fn ns_datetosecs(s: *const c_char, bad: *mut c_int) -> u32 {
	// SAFETY: a C string and a writable flag by contract.
	unsafe {
		let t = date(bytes(s));
		*bad = t.is_none() as c_int;
		t.unwrap_or(0)
	}
}

fn date(s: &[u8]) -> Option<u32> {
	const BEFORE: [i64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
	if s.len() != 14 || !s.iter().all(u8::is_ascii_digit) {
		return None;
	}
	let n = |a: usize, b: usize, low: i64, high: i64| {
		let v = s[a..b].iter().fold(0, |v, c| v * 10 + (c - b'0') as i64);
		(low..=high).contains(&v).then_some(v)
	};
	let (year, month, day) = (n(0, 4, 1970, 9999)?, n(4, 6, 1, 12)?, n(6, 8, 1, 31)?);
	let (hour, minute, second) = (n(8, 10, 0, 23)?, n(10, 12, 0, 59)?, n(12, 14, 0, 59)?);
	let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
	let y = year - 1;
	let leaps = y / 4 - y / 100 + y / 400 - (1969 / 4 - 1969 / 100 + 1969 / 400);
	let days = (year - 1970) * 365 + leaps + BEFORE[month as usize - 1] + (leap && month > 2) as i64 + day - 1;
	Some((days * 86400 + hour * 3600 + minute * 60 + second) as u32)
}

//! Network prefixes as text, IPv6 options and source filters.

use crate::util::{self, bytes};
use crate::{abi, musl};
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::fmt::Write;

const ENOENT: c_int = 2;
const EINVAL: c_int = 22;
const EMSGSIZE: c_int = 90;
const EAFNOSUPPORT: c_int = 97;
const EADDRNOTAVAIL: c_int = 99;
const AF_INET: c_int = 2;
const AF_INET6: c_int = 10;

// ---- Prefixes ----------------------------------------------------------------------

/// `10.1/16`, `10.1` with the bits of its class, or `0x0a01`. Returns the bits.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet_net_pton(family: c_int, s: *const c_char, out: *mut u8, size: usize) -> c_int {
	if family != AF_INET {
		return util::fail(EAFNOSUPPORT);
	}
	// SAFETY: a C string by contract.
	match prefix(unsafe { bytes(s) }) {
		Ok((b, bits)) if b.len() <= size => {
			// SAFETY: just checked to fit.
			unsafe { core::ptr::copy_nonoverlapping(b.as_ptr(), out, b.len()) };
			bits
		}
		Ok(_) => util::fail(EMSGSIZE),
		Err(e) => util::fail(e),
	}
}

fn prefix(s: &[u8]) -> Result<(Vec<u8>, c_int), c_int> {
	let mut b = Vec::new();
	let end = s.iter().position(|c| *c == b'/').unwrap_or(s.len());
	let address = &s[..end];
	if let Some(hex) = address.strip_prefix(b"0x").or(address.strip_prefix(b"0X")) {
		if hex.is_empty() {
			return Err(ENOENT);
		}
		for pair in hex.chunks(2) {
			let mut v = 0;
			for i in 0..2 {
				// A digit alone is the upper half.
				let c = pair.get(i).copied().unwrap_or(b'0');
				v = v << 4 | (c as char).to_digit(16).ok_or(ENOENT)? as u8;
			}
			b.push(v);
		}
	} else {
		for part in address.split(|c| *c == b'.') {
			if part.is_empty() || !part.iter().all(u8::is_ascii_digit) || b.len() == 4 {
				return Err(ENOENT);
			}
			let v = part.iter().fold(0u32, |v, c| v.saturating_mul(10).saturating_add((c - b'0') as u32));
			b.push(u8::try_from(v).map_err(|_| ENOENT)?);
		}
	}
	if b.len() > 4 {
		return Err(EMSGSIZE);
	}
	let bits = match s.get(end + 1..) {
		Some(n) => {
			if n.is_empty() || !n.iter().all(u8::is_ascii_digit) {
				return Err(ENOENT);
			}
			let n = n.iter().fold(0i32, |v, c| v.saturating_mul(10).saturating_add((c - b'0') as i32));
			if n > 32 {
				return Err(EMSGSIZE);
			}
			n
		}
		None => {
			let class = match b[0] {
				240.. => 32,
				224.. => 4,
				192.. => 24,
				128.. => 16,
				_ => 8,
			};
			// More bytes than the class has are part of the network, except
			// for multicast.
			if class >= 8 { class.max(b.len() as c_int * 8) } else { class }
		}
	};
	b.resize(b.len().max((bits as usize).div_ceil(8)), 0);
	Ok((b, bits))
}

struct Text(Vec<u8>);
impl Write for Text {
	fn write_str(&mut self, s: &str) -> core::fmt::Result {
		self.0.extend_from_slice(s.as_bytes());
		Ok(())
	}
}

/// # Safety
/// `out` has `size` bytes.
unsafe fn give(mut t: Text, out: *mut c_char, size: usize) -> *mut c_char {
	t.0.push(0);
	if t.0.len() > size {
		util::set_errno(EMSGSIZE);
		return core::ptr::null_mut();
	}
	// SAFETY: just checked to fit.
	unsafe { core::ptr::copy_nonoverlapping(t.0.as_ptr(), out.cast(), t.0.len()) };
	out
}

/// As many numbers as the bits reach into.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet_net_ntop(family: c_int, a: *const u8, bits: c_int, out: *mut c_char, size: usize) -> *mut c_char {
	let null = core::ptr::null_mut();
	if family != AF_INET {
		util::set_errno(EAFNOSUPPORT);
		return null;
	}
	if !(0..=32).contains(&bits) {
		util::set_errno(EINVAL);
		return null;
	}
	let mut t = Text(Vec::new());
	let mut left = bits;
	let mut i = 0;
	while left > 0 || i == 0 {
		// SAFETY: the address has a byte for every eight bits.
		let b = if left > 0 { unsafe { *a.add(i) } } else { 0 };
		let b = if left < 8 { b & !(0xffu32 >> left) as u8 } else { b };
		let _ = write!(t, "{}{b}", if i > 0 { "." } else { "" });
		left -= 8;
		i += 1;
	}
	let _ = write!(t, "/{bits}");
	// SAFETY: passed on to the caller.
	unsafe { give(t, out, size) }
}

/// A network number in host order. Observed on glibc: bytes that are zero are
/// left out.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet_neta(net: c_uint, out: *mut c_char, size: usize) -> *mut c_char {
	let mut t = Text(Vec::new());
	if net == 0 {
		let _ = t.write_str("0.0.0.0");
	}
	for b in net.to_be_bytes().into_iter().filter(|b| *b != 0) {
		let _ = write!(t, "{}{b}", if t.0.is_empty() { "" } else { "." });
	}
	// SAFETY: passed on to the caller.
	unsafe { give(t, out, size) }
}

// ---- RFC 3542: options in a hop-by-hop or destination header ----------------------------

const PAD1: u8 = 0;
const PADN: u8 = 1;
/// Next header and length, in units of 8 bytes without the first.
const HEADER: usize = 2;

/// Fills `n` bytes that carry no option.
fn pad(at: &mut [u8]) {
	if at.len() == 1 {
		at[0] = PAD1;
	} else if let [kind, len, rest @ ..] = at {
		*kind = PADN;
		*len = rest.len() as u8;
		rest.fill(0);
	}
}

/// # Safety
/// `p` is null or has `n` bytes.
unsafe fn buffer<'a>(p: *mut u8, n: usize) -> Option<&'a mut [u8]> {
	// SAFETY: as described.
	if p.is_null() { None } else { Some(unsafe { core::slice::from_raw_parts_mut(p, n) }) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_init(p: *mut u8, n: u32) -> c_int {
	// SAFETY: passed on to the caller.
	if let Some(b) = unsafe { buffer(p, n as usize) } {
		if n == 0 || !n.is_multiple_of(8) || n > 2048 {
			return -1;
		}
		b[1] = (n / 8 - 1) as u8;
	}
	HEADER as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_append(p: *mut u8, n: u32, at: c_int, kind: u8, len: u32, align: u8, data: *mut *mut u8) -> c_int {
	if at < HEADER as c_int || kind <= PADN || len > 255 || !matches!(align, 1 | 2 | 4 | 8) || align as u32 > len {
		return -1;
	}
	// The data and not the option has to be aligned.
	let at = at as usize;
	let start = (at + 2).next_multiple_of(align as usize) - 2;
	let end = start + 2 + len as usize;
	// SAFETY: passed on to the caller.
	unsafe {
		if let Some(b) = buffer(p, n as usize) {
			if end > b.len() {
				return -1;
			}
			pad(&mut b[at..start]);
			b[start] = kind;
			b[start + 1] = len as u8;
			*data = b.as_mut_ptr().add(start + 2);
		}
	}
	end as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_finish(p: *mut u8, n: u32, at: c_int) -> c_int {
	if at < HEADER as c_int {
		return -1;
	}
	let at = at as usize;
	let end = at.next_multiple_of(8);
	// SAFETY: passed on to the caller.
	if let Some(b) = unsafe { buffer(p, n as usize) } {
		if end > b.len() {
			return -1;
		}
		pad(&mut b[at..end]);
	}
	end as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_set_val(data: *mut u8, at: c_int, v: *const u8, n: u32) -> c_int {
	// SAFETY: the option has room by contract.
	unsafe { core::ptr::copy_nonoverlapping(v, data.add(at as usize), n as usize) };
	at + n as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_get_val(data: *const u8, at: c_int, v: *mut u8, n: u32) -> c_int {
	// SAFETY: as above.
	unsafe { core::ptr::copy_nonoverlapping(data.add(at as usize), v, n as usize) };
	at + n as c_int
}

/// The next option from `at` that `want` accepts, as (offset, kind, length).
fn next_option(b: &[u8], mut at: usize, want: impl Fn(u8) -> bool) -> Option<(usize, u8, usize)> {
	while at < b.len() {
		let kind = b[at];
		if kind == PAD1 {
			at += 1;
			continue;
		}
		let len = *b.get(at + 1)? as usize;
		let end = at + 2 + len;
		if end > b.len() {
			return None;
		}
		if kind != PADN && want(kind) {
			return Some((at + 2, kind, len));
		}
		at = end;
	}
	None
}

/// # Safety
/// As in RFC 3542: `p` is a complete header of `n` bytes.
unsafe fn walk(p: *mut u8, n: u32, at: c_int, len: *mut u32, data: *mut *mut u8, want: impl Fn(u8) -> bool) -> Option<(c_int, u8)> {
	// SAFETY: as described.
	unsafe {
		let b = buffer(p, n as usize)?;
		if b.len() < 8 || (b[1] as usize + 1) * 8 > b.len() {
			return None;
		}
		let (start, kind, size) = next_option(b, if at == 0 { HEADER } else { at.max(0) as usize }, want)?;
		*len = size as u32;
		*data = p.add(start);
		Some(((start + size) as c_int, kind))
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_next(p: *mut u8, n: u32, at: c_int, kind: *mut u8, len: *mut u32, data: *mut *mut u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some((end, k)) = walk(p, n, at, len, data, |_| true) else { return -1 };
		*kind = k;
		end
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_opt_find(p: *mut u8, n: u32, at: c_int, kind: u8, len: *mut u32, data: *mut *mut u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { walk(p, n, at, len, data, |k| k == kind).map_or(-1, |r| r.0) }
}

// ---- RFC 3542: routing headers ------------------------------------------------------------

type Addr = [u8; 16];
/// Next header, length, type, segments left, four reserved bytes.
const ROUTE: usize = 8;

#[unsafe(no_mangle)]
extern "C" fn inet6_rth_space(kind: c_int, n: c_int) -> u32 {
	if kind == 0 && (0..=127).contains(&n) { ROUTE as u32 + n as u32 * 16 } else { 0 }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_rth_init(p: *mut u8, len: u32, kind: c_int, n: c_int) -> *mut u8 {
	let need = inet6_rth_space(kind, n);
	if need == 0 || len < need {
		return core::ptr::null_mut();
	}
	// SAFETY: just checked to fit.
	unsafe {
		p.write_bytes(0, need as usize);
		*p.add(1) = 2 * n as u8;
	}
	p
}

/// # Safety
/// `p` is a routing header. The answer is `None` for another type than 0.
unsafe fn segments(p: *const u8) -> Option<usize> {
	// SAFETY: as described.
	unsafe { (*p.add(2) == 0).then(|| *p.add(1) as usize / 2) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_rth_add(p: *mut u8, a: *const Addr) -> c_int {
	// SAFETY: passed on to the caller; the header has room for its segments.
	unsafe {
		let used = *p.add(3) as usize;
		if segments(p).is_none_or(|n| used >= n) {
			return -1;
		}
		*p.add(ROUTE + 16 * used).cast::<Addr>() = *a;
		*p.add(3) += 1;
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_rth_segments(p: *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { segments(p).map_or(-1, |n| n as c_int) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_rth_getaddr(p: *const u8, i: c_int) -> *const u8 {
	// SAFETY: passed on to the caller.
	unsafe {
		match segments(p) {
			Some(n) if (0..n as c_int).contains(&i) => p.add(ROUTE + 16 * i as usize),
			_ => core::ptr::null(),
		}
	}
}

/// The way back. Both headers may be the same.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_rth_reverse(from: *const u8, to: *mut u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let Some(n) = segments(from) else { return -1 };
		core::ptr::copy(from, to, ROUTE);
		let (a, b) = (from.add(ROUTE).cast::<Addr>(), to.add(ROUTE).cast::<Addr>());
		for i in 0..n.div_ceil(2) {
			let (x, y) = (*a.add(i), *a.add(n - 1 - i));
			*b.add(i) = y;
			*b.add(n - 1 - i) = x;
		}
		*to.add(3) = n as u8;
	}
	0
}

// ---- RFC 2292: options in ancillary data ------------------------------------------------------

#[repr(C)]
struct Cmsg {
	len: usize,
	level: c_int,
	kind: c_int,
}
abi::layout! { Cmsg = "struct cmsghdr" { level = "cmsg_level" }; }
const CMSG: usize = size_of::<Cmsg>();

#[unsafe(no_mangle)]
extern "C" fn inet6_option_space(n: c_int) -> c_int {
	(CMSG + (n.max(0) as usize + HEADER).next_multiple_of(8)) as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_option_init(p: *mut Cmsg, out: *mut *mut Cmsg, kind: c_int) -> c_int {
	const IPV6_HOPOPTS: c_int = 54;
	const IPV6_DSTOPTS: c_int = 59;
	const IPPROTO_IPV6: c_int = 41;
	if kind != IPV6_HOPOPTS && kind != IPV6_DSTOPTS {
		return -1;
	}
	// SAFETY: passed on to the caller.
	unsafe {
		p.write(Cmsg { len: CMSG, level: IPPROTO_IPV6, kind });
		*out = p;
	}
	0
}

/// Makes room for an option at a multiple of `mult` plus `plus`, padded in front
/// and up to the next 8 bytes.
unsafe fn room(c: *mut Cmsg, len: usize, mult: c_int, plus: c_int) -> *mut u8 {
	if !matches!(mult, 1 | 2 | 4 | 8) || !(0..=7).contains(&plus) {
		return core::ptr::null_mut();
	}
	// SAFETY: the caller made the buffer with inet6_option_space.
	unsafe {
		let data = c.cast::<u8>().add(CMSG);
		let mut at = (*c).len - CMSG;
		if at == 0 {
			// The kernel fills in the next header.
			data.write_bytes(0, HEADER);
			at = HEADER;
		}
		let (mult, plus) = (mult as usize, plus as usize);
		let start = at + (plus + 8 * mult - at % mult) % mult;
		let end = (start + len).next_multiple_of(8);
		if end / 8 > 256 {
			return core::ptr::null_mut();
		}
		let b = core::slice::from_raw_parts_mut(data, end);
		pad(&mut b[at..start]);
		pad(&mut b[start + len..]);
		b[1] = (end / 8 - 1) as u8;
		(*c).len = CMSG + end;
		data.add(start)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_option_append(c: *mut Cmsg, option: *const u8, mult: c_int, plus: c_int) -> c_int {
	// SAFETY: `option` is a complete one.
	unsafe {
		let n = if *option == PAD1 { 1 } else { 2 + *option.add(1) as usize };
		let to = room(c, n, mult, plus);
		if to.is_null() {
			return -1;
		}
		core::ptr::copy_nonoverlapping(option, to, n);
	}
	0
}

/// `len` counts the whole option.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_option_alloc(c: *mut Cmsg, len: c_int, mult: c_int, plus: c_int) -> *mut u8 {
	// SAFETY: passed on to the caller.
	unsafe { room(c, len.max(0) as usize, mult, plus) }
}

/// Goes from the option at `*at` to the next one, padding included. A null
/// starts at the beginning.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_option_next(c: *const Cmsg, at: *mut *mut u8) -> c_int {
	// SAFETY: passed on to the caller; every step stays inside the data.
	unsafe {
		let b = core::slice::from_raw_parts(c.cast::<u8>().add(CMSG), (*c).len.saturating_sub(CMSG));
		if b.len() < 8 {
			return -1;
		}
		let end = ((b[1] as usize + 1) * 8).min(b.len());
		let size = |i: usize| if b[i] == PAD1 { Some(1) } else { b.get(i + 1).map(|n| 2 + *n as usize) };
		let mut i = HEADER;
		if !(*at).is_null() {
			i = (*at as usize).wrapping_sub(b.as_ptr() as usize);
			if !(HEADER..end).contains(&i) {
				return -1;
			}
			i += size(i).unwrap_or(end);
		}
		*at = b.as_ptr().add(i.min(end)).cast_mut();
		if i < end && size(i).is_some_and(|n| i + n <= end) { 0 } else { -1 }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet6_option_find(c: *const Cmsg, at: *mut *mut u8, kind: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let mut p = *at;
		while inet6_option_next(c, &mut p) == 0 {
			if *p as c_int == kind {
				*at = p;
				return 0;
			}
		}
	}
	-1
}

// ---- Source filters ----------------------------------------------------------------------------------

const IP_MSFILTER: c_int = 41;
const MCAST_MSFILTER: c_int = 48;
type Storage = [u64; 16];

/// `struct ip_msfilter` up to its list of addresses.
#[repr(C)]
struct Filter4 {
	group: u32,
	interface: u32,
	mode: u32,
	count: u32,
}

/// `struct group_filter` up to its list of addresses.
#[repr(C)]
struct Filter {
	interface: u32,
	pad: u32,
	group: Storage,
	mode: u32,
	count: u32,
}
const _: () = assert!(size_of::<Filter4>() == abi::measured("field struct ip_msfilter.imsf_slist"));
const _: () = assert!(size_of::<Filter>() == abi::measured("field struct group_filter.gf_slist"));

/// A record with room for `n` items behind it, as 64-bit words.
fn with_list<H, T>(head: H, n: usize) -> Option<(Vec<u64>, u32)> {
	let size = n.checked_mul(size_of::<T>())?.checked_add(size_of::<H>())?;
	let mut v = alloc::vec![0u64; u32::try_from(size).ok()?.div_ceil(8) as usize];
	// SAFETY: the words are aligned for both records and have room for one.
	unsafe { v.as_mut_ptr().cast::<H>().write(head) };
	Some((v, size as u32))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn setipv4sourcefilter(fd: c_int, interface: u32, group: u32, mode: u32, n: u32, list: *const u32) -> c_int {
	let head = Filter4 { group, interface, mode, count: n };
	let Some((mut v, size)) = with_list::<_, u32>(head, n as usize) else { return util::fail(EINVAL) };
	// SAFETY: `list` has `n` addresses, and the record has room for them.
	unsafe {
		core::ptr::copy_nonoverlapping(list, v.as_mut_ptr().cast::<Filter4>().add(1).cast(), n as usize);
		musl::setsockopt(fd, 0, IP_MSFILTER, v.as_ptr().cast(), size)
	}
}

/// `*n` is the room in the list, and then how many there are.
#[unsafe(no_mangle)]
unsafe extern "C" fn getipv4sourcefilter(fd: c_int, interface: u32, group: u32, mode: *mut u32, n: *mut u32, list: *mut u32) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let room = *n;
		let head = Filter4 { group, interface, mode: 0, count: room };
		let Some((mut v, mut size)) = with_list::<_, u32>(head, room as usize) else { return util::fail(EINVAL) };
		let r = musl::getsockopt(fd, 0, IP_MSFILTER, v.as_mut_ptr().cast(), &mut size);
		if r == 0 {
			let f = v.as_ptr().cast::<Filter4>();
			(*mode, *n) = ((*f).mode, (*f).count);
			core::ptr::copy_nonoverlapping(f.add(1).cast(), list, room.min(*n) as usize);
		}
		r
	}
}

/// The level of the option for a group address, and the address with room.
unsafe fn group_of(group: *const c_void, len: u32) -> Result<(c_int, Storage), c_int> {
	const IPPROTO_IPV6: c_int = 41;
	let mut s = [0u64; 16];
	if len < 2 || len as usize > size_of::<Storage>() {
		return Err(EINVAL);
	}
	// SAFETY: `group` has `len` bytes.
	unsafe {
		core::ptr::copy_nonoverlapping(group.cast::<u8>(), s.as_mut_ptr().cast(), len as usize);
		match *s.as_ptr().cast::<u16>() as c_int {
			AF_INET => Ok((0, s)),
			AF_INET6 => Ok((IPPROTO_IPV6, s)),
			_ => Err(EADDRNOTAVAIL),
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn setsourcefilter(
	fd: c_int,
	interface: u32,
	group: *const c_void,
	len: u32,
	mode: u32,
	n: u32,
	list: *const Storage,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let (level, group) = match group_of(group, len) {
			Ok(g) => g,
			Err(e) => return util::fail(e),
		};
		let head = Filter { interface, pad: 0, group, mode, count: n };
		let Some((mut v, size)) = with_list::<_, Storage>(head, n as usize) else { return util::fail(EINVAL) };
		core::ptr::copy_nonoverlapping(list, v.as_mut_ptr().cast::<Filter>().add(1).cast(), n as usize);
		musl::setsockopt(fd, level, MCAST_MSFILTER, v.as_ptr().cast(), size)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getsourcefilter(
	fd: c_int,
	interface: u32,
	group: *const c_void,
	len: u32,
	mode: *mut u32,
	n: *mut u32,
	list: *mut Storage,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let (level, group) = match group_of(group, len) {
			Ok(g) => g,
			Err(e) => return util::fail(e),
		};
		let room = *n;
		let head = Filter { interface, pad: 0, group, mode: 0, count: room };
		let Some((mut v, mut size)) = with_list::<_, Storage>(head, room as usize) else { return util::fail(EINVAL) };
		let r = musl::getsockopt(fd, level, MCAST_MSFILTER, v.as_mut_ptr().cast(), &mut size);
		if r == 0 {
			let f = v.as_ptr().cast::<Filter>();
			(*mode, *n) = ((*f).mode, (*f).count);
			core::ptr::copy_nonoverlapping(f.add(1).cast(), list, room.min(*n) as usize);
		}
		r
	}
}

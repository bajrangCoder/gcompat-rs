//! Resource records as text, and the names of the numbers in them.

use crate::nsname::{below, expand, same_name, to_text, ttl_text};
use crate::util::{self, bytes};
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_ulong};
use core::fmt::Write;

const ENOSPC: c_int = 28;

const TYPES: [&str; 40] = [
	"", "A", "NS", "MD", "MF", "CNAME", "SOA", "MB", "MG", "MR", "NULL", "WKS", "PTR", "HINFO", "MINFO", "MX", "TXT", "RP", "AFSDB", "X25",
	"ISDN", "RT", "NSAP", "NSAP_PTR", "SIG", "KEY", "PX", "GPOS", "AAAA", "LOC", "NXT", "EID", "NIMLOC", "SRV", "ATMA", "NAPTR", "KX",
	"CERT", "", "DNAME",
];
const QUERIES: [&str; 6] = ["TSIG", "IXFR", "AXFR", "MAILB", "MAILA", "ANY"];
const RCODES: [&str; 19] = [
	"NOERROR", "FORMERR", "SERVFAIL", "NXDOMAIN", "NOTIMP", "REFUSED", "YXDOMAIN", "YXRRSET", "NXRRSET", "NOTAUTH", "NOTZONE", "", "", "",
	"", "", "BADSIG", "BADKEY", "BADTIME",
];
const OPTIONS: [(c_ulong, &str); 19] = [
	(0x1, "init"),
	(0x2, "debug"),
	(0x8, "use-vc"),
	(0x20, "igntc"),
	(0x40, "recurs"),
	(0x80, "defnam"),
	(0x100, "styopn"),
	(0x200, "dnsrch"),
	(0x1000, "noaliases"),
	(0x4000, "rotate"),
	(0x100000, "edns0"),
	(0x200000, "single-request"),
	(0x400000, "single-request-reopen"),
	(0x800000, "dnssec"),
	(0x1000000, "no-tld-query"),
	(0x2000000, "no-reload"),
	(0x4000000, "trust-ad"),
	(0x8000000, "no-aaaa"),
	(0, ""),
];

fn type_name(t: c_int) -> Option<&'static str> {
	let i = usize::try_from(t).ok()?;
	let s = TYPES.get(i).or_else(|| QUERIES.get(i.checked_sub(250)?))?;
	(!s.is_empty()).then_some(s)
}

fn class_name(c: c_int) -> Option<&'static str> {
	Some(match c {
		1 => "IN",
		3 => "CHAOS",
		4 => "HS",
		254 => "NONE",
		255 => "ANY",
		_ => return None,
	})
}

/// Collects text; formatting into it cannot fail.
#[derive(Default)]
struct Text(Vec<u8>);

impl Write for Text {
	fn write_str(&mut self, s: &str) -> core::fmt::Result {
		self.0.extend_from_slice(s.as_bytes());
		Ok(())
	}
}

macro_rules! put {
	($o:expr, $($a:tt)*) => {{ let _ = write!($o, $($a)*); }};
}

/// The static results of the `__p_...` functions.
struct Shown(UnsafeCell<[u8; 64]>);
// SAFETY: these functions are documented to share a result, so the program may
// not call them from two threads.
unsafe impl Sync for Shown {}

impl Shown {
	fn show(&self, t: &Text) -> *const c_char {
		// SAFETY: see above; one byte stays for the end.
		unsafe {
			let b = &mut *self.0.get();
			let n = t.0.len().min(b.len() - 1);
			b[..n].copy_from_slice(&t.0[..n]);
			b[n] = 0;
			b.as_ptr().cast()
		}
	}
}

macro_rules! names {
	($($name:ident($n:ident: $t:ty) $text:expr, $else:literal;)*) => {$(
		#[unsafe(no_mangle)]
		extern "C" fn $name($n: $t) -> *const c_char {
			static SHOWN: Shown = Shown(UnsafeCell::new([0; 64]));
			let mut o = Text::default();
			match $text {
				Some(s) => { let _ = o.write_str(s); }
				None => { put!(o, $else, $n); }
			}
			SHOWN.show(&o)
		}
	)*};
}
names! {
	__p_class(n: c_int) class_name(n), "{}";
	__p_type(n: c_int) type_name(n), "{}";
	__p_rcode(n: c_int) RCODES.get(n as usize).copied().filter(|s| !s.is_empty()), "{}";
	__p_option(n: c_ulong) OPTIONS.iter().find(|o| o.0 == n && n != 0).map(|o| o.1), "?0x{:x}?";
}

#[unsafe(no_mangle)]
extern "C" fn __p_time(t: u32) -> *const c_char {
	static SHOWN: Shown = Shown(UnsafeCell::new([0; 64]));
	SHOWN.show(&Text(ttl_text(t as u64)))
}

/// `ns_msg`: a message that ns_initparse has looked at.
#[repr(C)]
struct Msg {
	msg: *const u8,
	end: *const u8,
	id: u16,
	flags: u16,
	counts: [u16; 4],
	sections: [*const u8; 4],
	section: c_int,
	number: c_int,
	at: *const u8,
}

/// `ns_rr`: one record of it.
#[repr(C)]
struct Record {
	name: [c_char; 1025],
	kind: u16,
	class: u16,
	ttl: u32,
	len: u16,
	data: *const u8,
}

crate::abi::layout! {
	Msg = "ns_msg" { section = "_sect", at = "_msg_ptr" };
	Record = "ns_rr" { ttl = "ttl", data = "rdata" };
}

/// The header's own macro of this name does the same.
#[unsafe(no_mangle)]
extern "C" fn ns_msg_getflag(m: Msg, flag: c_int) -> c_int {
	/// Mask and shift: qr, opcode, aa, tc, rd, ra, z, ad, cd, rcode.
	const FLAGS: [(u16, u32); 10] =
		[(0x8000, 15), (0x7800, 11), (0x400, 10), (0x200, 9), (0x100, 8), (0x80, 7), (0x40, 6), (0x20, 5), (0x10, 4), (0xf, 0)];
	FLAGS.get(flag as usize).map_or(0, |(mask, shift)| ((m.flags & mask) >> shift) as c_int)
}

/// Fills with tabs up to `column`. What is too long for it gets two spaces, and
/// so does everything after it.
fn tabs(o: &mut Text, len: usize, column: usize, spaced: &mut bool) {
	if *spaced || len >= column - 1 {
		o.0.extend(b"  ");
		*spaced = true;
	} else {
		let n = (column - len - 1) / 8 + 1;
		o.0.resize(o.0.len() + n, b'\t');
	}
}

struct Printer<'a> {
	msg: &'a [u8],
	/// Where the data starts in the message.
	at: usize,
	data: &'a [u8],
	origin: Option<&'a [u8]>,
	o: Text,
}

/// Why a record cannot be shown as its type wants.
enum Fail {
	/// Show the rest as bytes.
	Format,
	/// A name that leads nowhere.
	Name,
}
type Done = Result<(), Fail>;

impl<'a> Printer<'a> {
	fn take(&mut self, n: usize) -> Result<&'a [u8], Fail> {
		let d = self.data.get(..n).ok_or(Fail::Format)?;
		self.data = &self.data[n..];
		self.at += n;
		Ok(d)
	}
	fn number(&mut self, n: usize) -> Result<u32, Fail> {
		Ok(self.take(n)?.iter().fold(0, |v, b| v << 8 | *b as u32))
	}
	/// A name given as text, relative to the origin.
	fn relative(&mut self, name: &[u8]) {
		let full = |o: &mut Text| {
			o.0.extend_from_slice(name);
			if name != b"." {
				o.0.push(b'.');
			}
		};
		match self.origin {
			None | Some(b"") => full(&mut self.o),
			Some(b".") => self.o.0.extend_from_slice(name),
			Some(origin) => match below(name, origin) {
				Some(b"") => self.o.0.push(b'@'),
				Some(s) => self.o.0.extend_from_slice(s),
				None => full(&mut self.o),
			},
		}
	}
	fn name(&mut self) -> Done {
		let (w, n) = expand(self.msg, self.at).ok_or(Fail::Name)?;
		self.take(n).map_err(|_| Fail::Name)?;
		let t = to_text(&w).ok_or(Fail::Name)?;
		self.relative(&t);
		Ok(())
	}
	/// A string with its length in front.
	fn string(&mut self) -> Done {
		let s = match self.data.first() {
			Some(&n) => self.data.get(1..1 + n as usize),
			None => None,
		};
		self.o.0.push(b'"');
		for &c in s.unwrap_or(b"") {
			if matches!(c, b'\n' | b'"' | b'\\') {
				self.o.0.push(b'\\');
			}
			self.o.0.push(c);
		}
		self.o.0.push(b'"');
		let n = s.ok_or(Fail::Format)?.len();
		self.take(n + 1).map(|_| ())
	}
	fn space(&mut self) {
		self.o.0.push(b' ');
	}

	fn data_of(&mut self, kind: u16) -> Done {
		match kind {
			// A
			1 => {
				let &[a, b, c, d] = self.data else { return Err(Fail::Format) };
				put!(self.o, "{a}.{b}.{c}.{d}");
			}
			// NS, CNAME, MB, MG, MR, PTR, DNAME
			2 | 5 | 7 | 8 | 9 | 12 | 39 => self.name()?,
			// SOA
			6 => {
				self.name()?;
				self.space();
				self.name()?;
				self.o.0.extend(b" (\n");
				if self.data.len() != 20 {
					return Err(Fail::Format);
				}
				let serial = self.number(4)?;
				put!(self.o, "\t\t\t\t\t{serial}\t\t; serial\n");
				for what in ["refresh", "retry", "expiry", "minimum"] {
					let t = ttl_text(self.number(4)? as u64);
					self.o.0.extend(b"\t\t\t\t\t");
					self.o.0.extend_from_slice(&t);
					put!(self.o, "{}\t\t; {what}\n", if what == "minimum" { " )" } else { "" });
				}
			}
			// WKS
			11 => {
				if self.data.len() < 5 {
					return Err(Fail::Format);
				}
				let d = self.take(5)?;
				put!(self.o, "{}.{}.{}.{} {} ( ", d[0], d[1], d[2], d[3], d[4]);
				let rest = self.take(self.data.len())?;
				let ports = (0..rest.len() * 8).filter(|i| rest[i / 8] & 0x80 >> (i % 8) != 0);
				for (n, port) in ports.enumerate() {
					if n % 10 == 0 {
						self.o.0.extend(b"\n\t\t\t\t");
					}
					put!(self.o, "{port} ");
				}
				self.o.0.push(b')');
			}
			// HINFO
			13 => {
				self.string()?;
				self.space();
				self.string()?;
			}
			// ISDN: the second string may be missing.
			20 => {
				self.string()?;
				self.space();
				if !self.data.is_empty() {
					self.string()?;
				}
			}
			// MINFO, RP
			14 | 17 => {
				self.name()?;
				self.space();
				self.name()?;
			}
			// MX, AFSDB, RT
			15 | 18 | 21 => {
				let n = self.number(2)?;
				put!(self.o, "{n} ");
				self.name()?;
			}
			// PX
			26 => {
				let n = self.number(2)?;
				put!(self.o, "{n} ");
				self.name()?;
				self.space();
				self.name()?;
			}
			// TXT
			16 => {
				while !self.data.is_empty() {
					self.string()?;
					if !self.data.is_empty() {
						self.space();
					}
				}
			}
			// X25
			19 => self.string()?,
			// NSAP
			22 => {
				let d = self.take(self.data.len())?;
				nsap(d, &mut self.o);
			}
			// AAAA
			28 => {
				let a: [u8; 16] = self.data.try_into().map_err(|_| Fail::Format)?;
				self.address(a);
			}
			// LOC
			29 => {
				if self.data.len() != 16 || self.data[0] != 0 {
					return Err(Fail::Format);
				}
				self.location()?;
			}
			// SRV
			33 => {
				if self.data.len() < 6 {
					return Err(Fail::Format);
				}
				let (a, b, c) = (self.number(2)?, self.number(2)?, self.number(2)?);
				put!(self.o, "{a} {b} {c} ");
				self.name()?;
			}
			// NAPTR
			35 => {
				if self.data.len() < 4 {
					return Err(Fail::Format);
				}
				let (a, b) = (self.number(2)?, self.number(2)?);
				put!(self.o, "{a} {b} ");
				for _ in 0..3 {
					self.string()?;
					self.space();
				}
				self.name()?;
			}
			// A6: an address without its first bits, and where those are.
			38 => {
				let bits = *self.data.first().ok_or(Fail::Format)? as usize;
				if bits > 128 {
					return Err(Fail::Format);
				}
				self.take(1)?;
				put!(self.o, "{bits} ");
				if bits < 128 {
					let skip = bits / 8;
					let mut a = [0; 16];
					a[skip..].copy_from_slice(self.take(16 - skip)?);
					self.address(a);
				}
				if bits > 0 {
					self.space();
					self.name()?;
				}
			}
			_ => {
				self.unknown("");
			}
		}
		Ok(())
	}

	fn address(&mut self, a: [u8; 16]) {
		put!(self.o, "{}", core::net::Ipv6Addr::from(a));
	}

	/// RFC 1876: size and precisions, then thousandths of a second of latitude
	/// and longitude and centimetres of altitude, each with an offset.
	fn location(&mut self) -> Done {
		const MIDDLE: i64 = 1 << 31;
		const GROUND: i64 = 10_000_000;
		self.take(1)?;
		let sizes = self.take(3)?;
		for (plus, minus) in [('N', 'S'), ('E', 'W')] {
			let v = self.number(4)? as i64 - MIDDLE;
			let a = v.abs();
			let (deg, min, sec) = (a / 3_600_000, a / 60_000 % 60, a % 60_000);
			put!(self.o, "{deg} {min:02} {:02}.{:03} {} ", sec / 1000, sec % 1000, if v < 0 { minus } else { plus });
		}
		let alt = self.number(4)? as i64 - GROUND;
		put!(self.o, "{}{}.{:02}m", if alt < 0 { "-" } else { "" }, alt.abs() / 100, alt.abs() % 100);
		for s in sizes {
			// A digit and a power of ten.
			let v = (s >> 4) as u64 * 10u64.pow((s & 15) as u32);
			put!(self.o, " {}.{:02}m", v / 100, v % 100);
		}
		Ok(())
	}

	/// All that is left, as RFC 3597 writes unknown data.
	fn unknown(&mut self, remark: &str) {
		put!(self.o, "\\# {}", self.data.len());
		if !remark.is_empty() || !self.data.is_empty() {
			put!(self.o, " ({remark}");
		}
		for line in self.data.chunks(16) {
			self.o.0.extend(b"\n\t");
			for b in line {
				put!(self.o, "{b:02x} ");
			}
			if line.len() < 16 {
				self.o.0.push(b')');
				tabs(&mut self.o, line.len() * 3 + 1, 48, &mut false);
			}
			self.o.0.extend(b"; ");
			self.o.0.extend(line.iter().map(|&b| if matches!(b, b' '..=b'~') { b } else { b'.' }));
		}
	}
}

/// 47.0005.80: a byte, then pairs of bytes.
fn nsap(d: &[u8], o: &mut Text) {
	for (i, b) in d.iter().enumerate() {
		if i % 2 == 1 {
			o.0.push(b'.');
		}
		put!(o, "{b:02X}");
	}
}

/// Writes `name TTL class type data` in columns. A name that is the same as
/// `before` is left out. The result is the length; `None` when it cannot be
/// shown.
fn print(
	msg: &[u8],
	name: &[u8],
	class: c_int,
	kind: u16,
	ttl: u32,
	at: usize,
	data: &[u8],
	before: Option<&[u8]>,
	origin: Option<&[u8]>,
) -> Option<Vec<u8>> {
	let mut p = Printer { msg, at, data, origin, o: Text::default() };
	let mut spaced = false;
	if before.is_some_and(|b| !b.is_empty() && same_name(b, name)) {
		p.o.0.extend(b"\t\t\t");
	} else {
		let bare = if name.is_empty() || name == b"." { b"." } else { name.strip_suffix(b".").unwrap_or(name) };
		p.relative(bare);
		let n = p.o.0.len();
		tabs(&mut p.o, n, 24, &mut spaced);
	}
	let start = p.o.0.len();
	p.o.0.extend(ttl_text(ttl as u64));
	match class_name(class) {
		Some(s) => put!(p.o, " {s}"),
		None => put!(p.o, " CLASS{class}"),
	}
	match type_name(kind as c_int) {
		Some(s) => put!(p.o, " {s}"),
		None => put!(p.o, " TYPE{kind}"),
	}
	let n = p.o.0.len() - start;
	tabs(&mut p.o, n, 16, &mut spaced);
	match p.data_of(kind) {
		Ok(()) => {}
		Err(Fail::Format) => p.unknown(" ; RR format error"),
		Err(Fail::Name) => return None,
	}
	Some(p.o.0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_sprintrrf(
	msg: *const u8,
	len: usize,
	name: *const c_char,
	class: c_int,
	kind: c_int,
	ttl: c_ulong,
	data: *const u8,
	data_len: usize,
	before: *const c_char,
	origin: *const c_char,
	out: *mut c_char,
	n: usize,
) -> c_int {
	// SAFETY: passed on to the caller: buffers with their sizes, C strings, and
	// data inside the message.
	unsafe {
		let part = |s: *const c_char| if s.is_null() { None } else { Some(bytes(s)) };
		let slice = |p: *const u8, n: usize| if p.is_null() { &[][..] } else { core::slice::from_raw_parts(p, n) };
		let at = (data as usize).wrapping_sub(msg as usize);
		let s = print(slice(msg, len), bytes(name), class, kind as u16, ttl as u32, at, slice(data, data_len), part(before), part(origin));
		match s {
			Some(mut s) if s.len() < n => {
				s.push(0);
				core::ptr::copy_nonoverlapping(s.as_ptr(), out.cast(), s.len());
				s.len() as c_int - 1
			}
			_ => util::fail(ENOSPC),
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ns_sprintrr(
	m: *const Msg,
	r: *const Record,
	before: *const c_char,
	origin: *const c_char,
	out: *mut c_char,
	n: usize,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let (m, r) = (&*m, &*r);
		let len = m.end as usize - m.msg as usize;
		let name = r.name.as_ptr();
		ns_sprintrrf(m.msg, len, name, r.class as c_int, r.kind as c_int, r.ttl as c_ulong, r.data, r.len as usize, before, origin, out, n)
	}
}

// ---- NSAP addresses ---------------------------------------------------------------------

/// Reads pairs of digits; dots, plus signs and slashes may stand between them.
/// Returns the number of bytes, 0 for bad text. Observed on glibc: a 0x in front
/// is bad text too.
#[unsafe(no_mangle)]
unsafe extern "C" fn inet_nsap_addr(s: *const c_char, out: *mut u8, max: c_int) -> u32 {
	// SAFETY: a C string by contract.
	let s = unsafe { bytes(s) };
	let mut n = 0;
	let mut i = 0;
	while i < s.len() && n < max {
		if matches!(s[i], b'.' | b'+' | b'/') {
			i += 1;
			continue;
		}
		let digit = |i: usize| s.get(i).and_then(|c| (*c as char).to_digit(16));
		let (Some(a), Some(b)) = (digit(i), digit(i + 1)) else { return 0 };
		// SAFETY: `n` is below the size that the caller gave.
		unsafe { *out.add(n as usize) = (a << 4 | b) as u8 };
		n += 1;
		i += 2;
	}
	n as u32
}

#[unsafe(no_mangle)]
unsafe extern "C" fn inet_nsap_ntoa(len: c_int, a: *const u8, out: *mut c_char) -> *mut c_char {
	const MAX: usize = 255;
	static SHARED: Shown1024 = Shown1024(UnsafeCell::new([0; 1024]));
	// SAFETY: `a` has `len` bytes; `out` is null or has room by contract, and
	// the shared result holds 255 bytes as text.
	unsafe {
		let mut o = Text::default();
		nsap(core::slice::from_raw_parts(a, (len.max(0) as usize).min(MAX)), &mut o);
		o.0.push(0);
		let to = if out.is_null() { SHARED.0.get().cast() } else { out };
		core::ptr::copy_nonoverlapping(o.0.as_ptr(), to.cast(), o.0.len());
		to
	}
}
struct Shown1024(UnsafeCell<[c_char; 1024]>);
// SAFETY: as for `Shown`.
unsafe impl Sync for Shown1024 {}

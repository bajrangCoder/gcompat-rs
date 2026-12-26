//! Databases in /etc that musl has no functions for, or functions that never
//! find anything: aliases, gshadow, hosts, networks, rpc, services, shadow,
//! netgroup and fstab.
//!
//! glibc asks /etc/nsswitch.conf where to look; this reads the files only.

use crate::reentrant::{Arena, Out, Record, Spwd, record};
use crate::util::{Lock, bytes};
use crate::{musl, util};
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_long, c_uint, c_void};
use core::mem::MaybeUninit;
use core::ptr::null_mut;

const ENOENT: c_int = 2;
const EINVAL: c_int = 22;
const ERANGE: c_int = 34;
const AF_INET: c_int = 2;

pub fn read(path: &CStr) -> Vec<u8> {
	const CLOEXEC: c_int = 0o2000000;
	const STEP: usize = 4096;
	let mut text = Vec::new();
	// SAFETY: a valid path; each read gets the room that was made for it.
	unsafe {
		let fd = musl::open(path.as_ptr(), CLOEXEC);
		if fd < 0 {
			return text;
		}
		loop {
			let at = text.len();
			text.resize(at + STEP, 0);
			let n = musl::read(fd, text[at..].as_mut_ptr().cast(), STEP);
			text.truncate(at + n.max(0) as usize);
			if n <= 0 {
				break;
			}
		}
		musl::close(fd);
	}
	text
}

/// What a parsed record points to, besides its line.
#[derive(Default)]
struct Pool {
	lists: Vec<Vec<*mut c_char>>,
	texts: Vec<Vec<u8>>,
}

impl Pool {
	fn list(&mut self, words: impl Iterator<Item = *mut c_char>) -> *mut *mut c_char {
		let mut l: Vec<_> = words.collect();
		l.push(null_mut());
		self.lists.push(l);
		self.lists.last_mut().map_or(null_mut(), |l| l.as_mut_ptr())
	}
	fn text(&mut self, t: &[u8]) -> *mut c_char {
		let mut v = Vec::with_capacity(t.len() + 1);
		v.extend_from_slice(t);
		v.push(0);
		self.texts.push(v);
		self.texts.last_mut().map_or(null_mut(), |t| t.as_mut_ptr().cast())
	}
}

/// A record that is one line of a file.
trait Entry: Record {
	/// `line` has no newline; what comes after a `#` is gone where the format
	/// has comments at the end of a line.
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Self>;
	/// Lines that begin with white space continue the one before.
	const CONTINUES: bool = false;
}

fn space(c: &u8) -> bool {
	c.is_ascii_whitespace()
}

fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
	line.split(space).filter(|w| !w.is_empty())
}

fn uncomment(line: &[u8]) -> &[u8] {
	line.split(|c| *c == b'#').next().unwrap_or(line)
}

/// The lines of a file from `at` on that hold a record.
fn next_entry<T: Entry>(text: &[u8], at: &mut usize, pool: &mut Pool) -> Option<T> {
	while *at < text.len() {
		let end = |from: usize| text[from..].iter().position(|c| *c == b'\n').map_or(text.len(), |n| from + n);
		let mut stop = end(*at);
		while T::CONTINUES && text.get(stop + 1).is_some_and(|c| matches!(c, b' ' | b'\t')) {
			stop = end(stop + 1);
		}
		let line = &text[*at..stop];
		*at = stop + 1;
		if let Some(r) = T::parse(line, pool) {
			return Some(r);
		}
	}
	None
}

/// A static result, replaced by the next one.
struct Kept<T>(Lock, UnsafeCell<(MaybeUninit<T>, Vec<u8>)>);
// SAFETY: only touched under the lock. The program reads the result without
// one, which these functions are documented not to allow from two threads.
unsafe impl<T> Sync for Kept<T> {}

impl<T: Record> Kept<T> {
	const fn new() -> Kept<T> {
		Kept(Lock::new(), UnsafeCell::new((MaybeUninit::uninit(), Vec::new())))
	}
	fn keep(&self, r: Option<T>) -> *mut T {
		let Some(r) = r else { return null_mut() };
		let _g = self.0.lock();
		// SAFETY: under the lock; the strings of `r` are alive.
		unsafe {
			let (record, buf) = &mut *self.1.get();
			loop {
				let mut a = Arena { at: buf.as_mut_ptr(), left: buf.len() };
				if let Some(v) = r.store(&mut a) {
					return record.write(v);
				}
				let size = buf.len() * 2 + 256;
				buf.resize(size, 0);
			}
		}
	}
}

struct Place {
	text: Option<Vec<u8>>,
	at: usize,
}

/// A file with the position of the functions that walk through it.
struct Db<T> {
	path: &'static CStr,
	lock: Lock,
	place: UnsafeCell<Place>,
	walked: Kept<T>,
	found: Kept<T>,
}
// SAFETY: the place is only touched under the lock.
unsafe impl<T> Sync for Db<T> {}

impl<T: Entry> Db<T> {
	const fn new(path: &'static CStr) -> Db<T> {
		Db { path, lock: Lock::new(), place: UnsafeCell::new(Place { text: None, at: 0 }), walked: Kept::new(), found: Kept::new() }
	}
	/// Both `set...ent` and `end...ent`.
	fn rewind(&self) {
		let _g = self.lock.lock();
		// SAFETY: under the lock.
		unsafe { *self.place.get() = Place { text: None, at: 0 } };
	}
	/// Gives the next record to `f`; when that fails the place stays.
	fn step<R>(&self, f: impl FnOnce(Option<T>) -> Result<R, R>) -> R {
		let _g = self.lock.lock();
		// SAFETY: under the lock.
		let p = unsafe { &mut *self.place.get() };
		let text = p.text.get_or_insert_with(|| read(self.path));
		let mut at = p.at;
		let mut pool = Pool::default();
		match f(next_entry(text, &mut at, &mut pool)) {
			Ok(r) => {
				p.at = at;
				r
			}
			Err(r) => r,
		}
	}
	fn next(&self) -> *mut T {
		self.step(|r| Ok(self.walked.keep(r)))
	}
	unsafe fn next_r(&self, out: Out<T>) -> c_int {
		// SAFETY: the caller of the `_r` function passed valid memory.
		self.step(|r| unsafe {
			out.none();
			match r {
				None => Ok(ENOENT),
				Some(r) if out.put(&r) => Ok(0),
				Some(_) => Err(ERANGE),
			}
		})
	}
	fn search<R>(&self, want: impl Fn(&T) -> bool, f: impl FnOnce(Option<T>) -> R) -> R {
		let text = read(self.path);
		let mut at = 0;
		loop {
			let mut pool = Pool::default();
			match next_entry::<T>(&text, &mut at, &mut pool) {
				Some(r) if !want(&r) => {}
				r => return f(r),
			}
		}
	}
	fn find(&self, want: impl Fn(&T) -> bool) -> *mut T {
		self.search(want, |r| self.found.keep(r))
	}
	/// Not found is success with a null result.
	unsafe fn find_r(&self, want: impl Fn(&T) -> bool, out: Out<T>) -> c_int {
		// SAFETY: as in next_r.
		self.search(want, |r| unsafe {
			out.none();
			if r.is_none_or(|r| out.put(&r)) { 0 } else { ERANGE }
		})
	}
}

macro_rules! database {
	($db:ident: $t:ty = $path:literal, $set:ident($($a:ty)?) $end:ident $next:ident $($next_r:ident)?) => {
		static $db: Db<$t> = Db::new($path);
		#[unsafe(no_mangle)]
		extern "C" fn $set($(_: $a)?) {
			$db.rewind()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $end() {
			$db.rewind()
		}
		#[unsafe(no_mangle)]
		extern "C" fn $next() -> *mut $t {
			$db.next()
		}
		$(#[unsafe(no_mangle)]
		unsafe extern "C" fn $next_r(record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t) -> c_int {
			// SAFETY: passed on to the caller.
			unsafe { $db.next_r(Out { record, buf, len, result }) }
		})?
	};
}

/// A lookup in both forms. `$want` compares a record with the arguments.
macro_rules! lookup {
	($db:ident: $t:ty, $name:ident $name_r:ident ($($a:ident: $at:ty),*) $want:expr) => {
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $at),*) -> *mut $t {
			$db.find($want)
		}
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name_r($($a: $at,)* record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t) -> c_int {
			// SAFETY: passed on to the caller.
			unsafe { $db.find_r($want, Out { record, buf, len, result }) }
		}
	};
}

/// Compares two C strings.
fn same(a: *const c_char, b: *const c_char) -> bool {
	// SAFETY: one comes from a record, the other from the caller; both are valid.
	unsafe { bytes(a) == bytes(b) }
}

fn same_word(a: *const c_char, b: *const c_char) -> bool {
	// SAFETY: as above.
	unsafe { bytes(a).eq_ignore_ascii_case(bytes(b)) }
}

/// Whether a record goes by this name.
fn named(name: *const c_char, aliases: *mut *mut c_char, want: *const c_char) -> bool {
	// SAFETY: the list of a record ends with a null.
	same(name, want) || (0..).map(|i| unsafe { *aliases.add(i) }).take_while(|a| !a.is_null()).any(|a| same(a, want))
}

// ---- Mail aliases ---------------------------------------------------------------

record!(Aliasent = "struct aliasent" { name: str, len: usize, members: list, local: c_int });

fn members(line: &[u8], out: &mut Vec<Vec<u8>>, depth: u32) {
	for m in line.split(|c| matches!(c, b',' | b'\n')).map(<[u8]>::trim_ascii).filter(|m| !m.is_empty()) {
		match m.strip_prefix(b":include:") {
			Some(path) if depth < 8 => {
				let mut p = path.trim_ascii().to_vec();
				p.push(0);
				let Ok(p) = CStr::from_bytes_until_nul(&p) else { continue };
				for l in read(p).split(|c| *c == b'\n') {
					members(uncomment(l), out, depth + 1);
				}
			}
			Some(_) => {}
			None => out.push(m.to_vec()),
		}
	}
}

impl Entry for Aliasent {
	const CONTINUES: bool = true;
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Aliasent> {
		let mut clean = Vec::new();
		for l in line.split(|c| *c == b'\n') {
			clean.extend_from_slice(uncomment(l));
			clean.push(b'\n');
		}
		let colon = clean.iter().position(|c| *c == b':')?;
		let name = clean[..colon].trim_ascii();
		let mut list = Vec::new();
		members(&clean[colon + 1..], &mut list, 0);
		if name.is_empty() || list.is_empty() {
			return None;
		}
		let words: Vec<_> = list.iter().map(|m| pool.text(m)).collect();
		Some(Aliasent { name: pool.text(name), len: words.len(), members: pool.list(words.into_iter()), local: 1 })
	}
}

database!(ALIASES: Aliasent = c"/etc/aliases", setaliasent() endaliasent getaliasent getaliasent_r);
lookup!(ALIASES: Aliasent, getaliasbyname getaliasbyname_r (name: *const c_char)
	|a| same_word(a.name, name));

// ---- Shadow passwords --------------------------------------------------------------

record!(Sgrp = "struct sgrp" { name: str, passwd: str, adm: list, mem: list });

impl Entry for Sgrp {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Sgrp> {
		if line.is_empty() || line[0] == b'#' {
			return None;
		}
		sgrp(line, pool)
	}
}

fn sgrp(line: &[u8], pool: &mut Pool) -> Option<Sgrp> {
	let mut f = line.splitn(4, |c| *c == b':');
	let name = pool.text(f.next()?);
	let passwd = pool.text(f.next().unwrap_or(b""));
	let mut list = || {
		let w: Vec<_> = f
			.next()
			.unwrap_or(b"")
			.split(|c| *c == b',')
			.map(<[u8]>::trim_ascii_start)
			.filter(|m| !m.is_empty())
			.map(|m| pool.text(m))
			.collect();
		pool.list(w.into_iter())
	};
	Some(Sgrp { name, passwd, adm: list(), mem: list() })
}

database!(GSHADOW: Sgrp = c"/etc/gshadow", setsgent() endsgent getsgent getsgent_r);
lookup!(GSHADOW: Sgrp, getsgnam getsgnam_r (name: *const c_char) |g| same(g.name, name));

impl Entry for Spwd {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Spwd> {
		if line.first() == Some(&b'#') {
			return None;
		}
		let mut f = line.split(|c| *c == b':');
		let (name, pwdp) = (f.next()?, f.next()?);
		// Empty means "not set".
		let mut number = || match f.next()? {
			b"" => Some(-1),
			n => core::str::from_utf8(n).ok()?.parse::<c_long>().ok(),
		};
		let s = Spwd {
			name: pool.text(name),
			pwdp: pool.text(pwdp),
			lstchg: number()?,
			min: number()?,
			max: number()?,
			warn: number()?,
			inact: number()?,
			expire: number()?,
			flag: number()?,
		};
		f.next().is_none().then_some(s)
	}
}

database!(SHADOW: Spwd = c"/etc/shadow", setspent() endspent getspent getspent_r);

/// The functions that parse a string.
macro_rules! from_string {
	($($name:ident $name_r:ident = $parse:path => $t:ty;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(s: *const c_char) -> *mut $t {
			static RESULT: Kept<$t> = Kept::new();
			// SAFETY: `s` is a C string by contract.
			RESULT.keep($parse(unsafe { bytes(s) }, &mut Pool::default()))
		}
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name_r(s: *const c_char, record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t) -> c_int {
			let out = Out { record, buf, len, result };
			let mut pool = Pool::default();
			// SAFETY: passed on to the caller. Observed on glibc: a bad line is
			// success with a null result.
			unsafe {
				out.none();
				if $parse(bytes(s), &mut pool).is_none_or(|r| out.put(&r)) { 0 } else { ERANGE }
			}
		}
	)*};
}
from_string! {
	sgetsgent sgetsgent_r = sgrp => Sgrp;
	sgetspent sgetspent_r = Spwd::parse => Spwd;
}

/// The next record of an open stream. On `Err` the stream goes back.
unsafe fn from_stream<R>(f: *mut c_void, give: impl FnOnce(Option<Sgrp>) -> Result<R, R>) -> R {
	let mut line = Vec::new();
	let mut part = [0u8; 256];
	// SAFETY: `f` is a stream; the buffer is passed with its size.
	unsafe {
		loop {
			let at = musl::ftello(f);
			line.clear();
			while line.last() != Some(&b'\n') && !musl::fgets(part.as_mut_ptr().cast(), part.len() as c_int, f).is_null() {
				line.extend_from_slice(bytes(part.as_ptr().cast()));
			}
			if line.is_empty() {
				return give(None).unwrap_or_else(|r| r);
			}
			let mut pool = Pool::default();
			if let Some(r) = Sgrp::parse(line.trim_ascii_end(), &mut pool) {
				return give(Some(r)).unwrap_or_else(|r| {
					musl::fseeko(f, at, 0);
					r
				});
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fgetsgent(f: *mut c_void) -> *mut Sgrp {
	static RESULT: Kept<Sgrp> = Kept::new();
	// SAFETY: passed on to the caller.
	unsafe { from_stream(f, |r| Ok(RESULT.keep(r))) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fgetsgent_r(f: *mut c_void, record: *mut Sgrp, buf: *mut c_char, len: usize, result: *mut *mut Sgrp) -> c_int {
	let out = Out { record, buf, len, result };
	// SAFETY: passed on to the caller.
	unsafe {
		out.none();
		from_stream(f, |r| match r {
			None => Ok(ENOENT),
			Some(r) if out.put(&r) => Ok(0),
			Some(_) => Err(ERANGE),
		})
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn putsgent(g: *const Sgrp, f: *mut c_void) -> c_int {
	// SAFETY: a valid record and stream; the lists end with a null.
	unsafe {
		let text = |s: *mut c_char| if s.is_null() { &b""[..] } else { bytes(s) };
		let g = &*g;
		let bad = |s: &[u8]| s.iter().any(|c| matches!(c, b':' | b'\n'));
		if g.name.is_null() || bad(text(g.name)) || bad(text(g.passwd)) {
			return util::fail(EINVAL);
		}
		let mut line = text(g.name).to_vec();
		line.push(b':');
		line.extend_from_slice(text(g.passwd));
		for l in [g.adm, g.mem] {
			line.push(b':');
			let mut i = 0;
			while !l.is_null() && !(*l.add(i)).is_null() {
				let m = bytes(*l.add(i));
				if bad(m) || m.contains(&b',') {
					return util::fail(EINVAL);
				}
				if i > 0 {
					line.push(b',');
				}
				line.extend_from_slice(m);
				i += 1;
			}
		}
		line.push(b'\n');
		if musl::fwrite(line.as_ptr().cast(), 1, line.len(), f) == line.len() { 0 } else { -1 }
	}
}

// ---- Services and RPC programs ---------------------------------------------------------

record!(Servent = "struct servent" { name: str, aliases: list, port: c_int, proto: str });
record!(Rpcent = "struct rpcent" { name: str, aliases: list, number: c_int });

impl Entry for Servent {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Servent> {
		let mut w = words(uncomment(line));
		let (name, port) = (w.next()?, w.next()?);
		let slash = port.iter().position(|c| *c == b'/')?;
		let n: u16 = core::str::from_utf8(&port[..slash]).ok()?.parse().ok()?;
		let rest: Vec<_> = w.map(|a| pool.text(a)).collect();
		Some(Servent {
			name: pool.text(name),
			aliases: pool.list(rest.into_iter()),
			port: n.to_be() as c_int,
			proto: pool.text(&port[slash + 1..]),
		})
	}
}
database!(SERVICES: Servent = c"/etc/services", setservent(c_int) endservent getservent getservent_r);

impl Entry for Rpcent {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Rpcent> {
		let mut w = words(uncomment(line));
		let (name, number) = (w.next()?, w.next()?);
		let number = core::str::from_utf8(number).ok()?.parse().ok()?;
		let rest: Vec<_> = w.map(|a| pool.text(a)).collect();
		Some(Rpcent { name: pool.text(name), aliases: pool.list(rest.into_iter()), number })
	}
}
database!(RPC: Rpcent = c"/etc/rpc", setrpcent(c_int) endrpcent getrpcent getrpcent_r);
lookup!(RPC: Rpcent, getrpcbyname getrpcbyname_r (name: *const c_char) |r| named(r.name, r.aliases, name));
lookup!(RPC: Rpcent, getrpcbynumber getrpcbynumber_r (number: c_int) |r| r.number == number);

// ---- Networks and hosts -------------------------------------------------------------------

record!(Netent = "struct netent" { name: str, aliases: list, addrtype: c_int, net: c_uint });

/// A network number in host order, filled up to four parts from the left.
fn network(s: &[u8]) -> Option<u32> {
	let mut v = 0;
	let mut parts = 0;
	for p in s.split(|c| *c == b'.') {
		let p = core::str::from_utf8(p).ok()?;
		let n = match p.strip_prefix("0x").or(p.strip_prefix("0X")) {
			Some(h) => u8::from_str_radix(h, 16).ok()?,
			None if p.len() > 1 && p.starts_with('0') => u8::from_str_radix(p, 8).ok()?,
			None => p.parse().ok()?,
		};
		v = v << 8 | n as u32;
		parts += 1;
	}
	(parts <= 4).then(|| v << (8 * (4 - parts)))
}

impl Entry for Netent {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Netent> {
		let mut w = words(uncomment(line));
		let (name, net) = (w.next()?, w.next()?);
		let net = network(net)?;
		let rest: Vec<_> = w.map(|a| pool.text(a)).collect();
		Some(Netent { name: pool.text(name), aliases: pool.list(rest.into_iter()), addrtype: AF_INET, net })
	}
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Hostent {
	name: *mut c_char,
	aliases: *mut *mut c_char,
	addrtype: c_int,
	length: c_int,
	addrs: *mut *mut c_char,
}
crate::abi::layout! { Hostent = "struct hostent" {}; }

impl Record for Hostent {
	unsafe fn store(&self, a: &mut Arena) -> Option<Hostent> {
		// SAFETY: a record of `parse`: one address of four bytes.
		unsafe {
			let addr = a.take(4, 4)?;
			core::ptr::copy_nonoverlapping((*self.addrs).cast::<u8>(), addr, 4);
			let addrs = a.take(2 * size_of::<usize>(), align_of::<usize>())?.cast::<*mut c_char>();
			*addrs = addr.cast();
			*addrs.add(1) = null_mut();
			Some(Hostent { name: a.string(self.name)?, aliases: a.list(self.aliases)?, addrs, ..*self })
		}
	}
}

impl Entry for Hostent {
	/// Observed on glibc: IPv4 addresses only, with ::1 as 127.0.0.1.
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Hostent> {
		let mut w = words(uncomment(line));
		let addr = match w.next()? {
			b"::1" => [127, 0, 0, 1],
			a => core::str::from_utf8(a).ok()?.parse::<core::net::Ipv4Addr>().ok()?.octets(),
		};
		let name = pool.text(w.next()?);
		let rest: Vec<_> = w.map(|a| pool.text(a)).collect();
		let addr = pool.text(&addr);
		Some(Hostent { name, aliases: pool.list(rest.into_iter()), addrtype: AF_INET, length: 4, addrs: pool.list([addr].into_iter()) })
	}
}

database!(NETWORKS: Netent = c"/etc/networks", setnetent(c_int) endnetent getnetent);
database!(HOSTS: Hostent = c"/etc/hosts", sethostent(c_int) endhostent gethostent);

/// The `_r` functions with an extra place for `h_errno`.
macro_rules! with_h_errno {
	($($name:ident($($a:ident: $at:ty),*) $t:ty = $call:expr, $none:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(
			$($a: $at,)* record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t, why: *mut c_int,
		) -> c_int {
			const NETDB_INTERNAL: c_int = -1;
			let out = Out { record, buf, len, result };
			// SAFETY: passed on to the caller.
			unsafe {
				let r = $call(out);
				if r != 0 {
					*why = NETDB_INTERNAL;
				} else if (*result).is_null() {
					*why = $none;
				}
				r
			}
		}
	)*};
}
const HOST_NOT_FOUND: c_int = 1;

fn numbered(n: &Netent, net: c_uint, kind: c_int) -> bool {
	(kind == 0 || kind == n.addrtype) && n.net == net
}

with_h_errno! {
	getnetent_r() Netent = |o| NETWORKS.next_r(o), 0;
	gethostent_r() Hostent = |o| HOSTS.next_r(o), 0;
	getnetbyname_r(name: *const c_char) Netent = |o| NETWORKS.find_r(|n| named(n.name, n.aliases, name), o), HOST_NOT_FOUND;
	getnetbyaddr_r(net: c_uint, kind: c_int) Netent = |o| NETWORKS.find_r(|n| numbered(n, net, kind), o), HOST_NOT_FOUND;
}

fn or_not_found(n: *mut Netent) -> *mut Netent {
	if n.is_null() {
		// SAFETY: musl returns the calling thread's valid h_errno address.
		unsafe { *musl::__h_errno_location() = HOST_NOT_FOUND };
	}
	n
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getnetbyname(name: *const c_char) -> *mut Netent {
	or_not_found(NETWORKS.find(|n| named(n.name, n.aliases, name)))
}

#[unsafe(no_mangle)]
extern "C" fn getnetbyaddr(net: c_uint, kind: c_int) -> *mut Netent {
	or_not_found(NETWORKS.find(|n| numbered(n, net, kind)))
}

// ---- Netgroups --------------------------------------------------------------------------------

/// Host, user and domain. Nothing stands for anything.
type Triple = [Option<Vec<u8>>; 3];

/// Adds the members of `name` and of the groups in it. False for no such group.
fn expand(text: &[u8], name: &[u8], seen: &mut Vec<Vec<u8>>, out: &mut Vec<Triple>) -> bool {
	if seen.iter().any(|s| s == name) {
		return true;
	}
	seen.push(name.to_vec());
	let mut found = false;
	let mut at = 0;
	while at < text.len() {
		// A backslash at the end of a line continues it.
		let mut line = Vec::new();
		loop {
			let end = text[at..].iter().position(|c| *c == b'\n').map_or(text.len(), |n| at + n);
			line.extend_from_slice(&text[at..end]);
			at = end + 1;
			if line.last() != Some(&b'\\') || at >= text.len() {
				break;
			}
			line.pop();
			line.push(b' ');
		}
		let line = uncomment(&line).trim_ascii();
		let end = line.iter().position(space).unwrap_or(line.len());
		if &line[..end] != name || name.is_empty() {
			continue;
		}
		found = true;
		let mut rest = line[end..].trim_ascii_start();
		while !rest.is_empty() {
			if rest[0] == b'(' {
				let Some(close) = rest.iter().position(|c| *c == b')') else { break };
				let mut f = rest[1..close].splitn(3, |c| *c == b',').map(<[u8]>::trim_ascii);
				if let (Some(h), Some(u), Some(d)) = (f.next(), f.next(), f.next()) {
					out.push([h, u, d].map(|s| (!s.is_empty()).then(|| s.to_vec())));
				}
				rest = rest[close + 1..].trim_ascii_start();
			} else {
				let end = rest.iter().position(|c| space(c) || *c == b'(').unwrap_or(rest.len());
				expand(text, &rest[..end], seen, out);
				rest = rest[end..].trim_ascii_start();
			}
		}
	}
	found
}

struct Netgroup {
	lock: Lock,
	list: UnsafeCell<Vec<Triple>>,
	shown: UnsafeCell<[Vec<u8>; 3]>,
}
// SAFETY: only touched under the lock.
unsafe impl Sync for Netgroup {}
static NETGROUP: Netgroup =
	Netgroup { lock: Lock::new(), list: UnsafeCell::new(Vec::new()), shown: UnsafeCell::new([const { Vec::new() }; 3]) };

fn netgroup(name: *const c_char) -> (bool, Vec<Triple>) {
	let mut out = Vec::new();
	// SAFETY: `name` is a C string by contract.
	let found = expand(&read(c"/etc/netgroup"), unsafe { bytes(name) }, &mut Vec::new(), &mut out);
	(found, out)
}

#[unsafe(no_mangle)]
extern "C" fn setnetgrent(name: *const c_char) -> c_int {
	let (found, mut list) = netgroup(name);
	list.reverse();
	let _g = NETGROUP.lock.lock();
	// SAFETY: under the lock.
	unsafe { *NETGROUP.list.get() = list };
	found as c_int
}

#[unsafe(no_mangle)]
extern "C" fn endnetgrent() {
	let _g = NETGROUP.lock.lock();
	// SAFETY: under the lock.
	unsafe { *NETGROUP.list.get() = Vec::new() };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getnetgrent(host: *mut *mut c_char, user: *mut *mut c_char, domain: *mut *mut c_char) -> c_int {
	let _g = NETGROUP.lock.lock();
	// SAFETY: under the lock; the three places are writable.
	unsafe {
		let Some(t) = (*NETGROUP.list.get()).pop() else { return 0 };
		let shown = &mut *NETGROUP.shown.get();
		for ((out, s), keep) in [host, user, domain].into_iter().zip(t).zip(shown) {
			*out = s.map_or(null_mut(), |mut s| {
				s.push(0);
				*keep = s;
				keep.as_mut_ptr().cast()
			});
		}
	}
	1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getnetgrent_r(
	host: *mut *mut c_char,
	user: *mut *mut c_char,
	domain: *mut *mut c_char,
	buf: *mut c_char,
	len: usize,
) -> c_int {
	let _g = NETGROUP.lock.lock();
	let mut a = Arena { at: buf.cast(), left: len };
	// SAFETY: under the lock; the three places are writable.
	unsafe {
		let list = &mut *NETGROUP.list.get();
		let Some(t) = list.last() else { return 0 };
		for (out, s) in [host, user, domain].into_iter().zip(t) {
			*out = null_mut();
			if let Some(s) = s {
				let Some(p) = a.take(s.len() + 1, 1) else {
					util::set_errno(ERANGE);
					return 0;
				};
				core::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len());
				*p.add(s.len()) = 0;
				*out = p.cast();
			}
		}
		list.pop();
	}
	1
}

/// Observed on glibc: upper and lower case matter for the user only.
#[unsafe(no_mangle)]
unsafe extern "C" fn innetgr(name: *const c_char, host: *const c_char, user: *const c_char, domain: *const c_char) -> c_int {
	// SAFETY: each is null or a C string.
	let want = [host, user, domain].map(|s| if s.is_null() { None } else { Some(unsafe { bytes(s) }) });
	let fits = |t: &Triple| {
		t.iter().zip(want).enumerate().all(|(i, (have, want))| match (have, want) {
			(Some(h), Some(w)) => {
				if i == 1 {
					h == w
				} else {
					h.eq_ignore_ascii_case(w)
				}
			}
			_ => true,
		})
	};
	netgroup(name).1.iter().any(fits) as c_int
}

// ---- fstab ----------------------------------------------------------------------------------------

record!(Fstab = "struct fstab" { spec: str, file: str, vfstype: str, mntops: str, kind: str, freq: c_int, passno: c_int });

/// White space inside a field is written as three octal digits.
fn unescape(s: &[u8]) -> Vec<u8> {
	let mut out = Vec::with_capacity(s.len());
	let mut i = 0;
	while i < s.len() {
		match s[i..] {
			[b'\\', a @ b'0'..=b'3', b @ b'0'..=b'7', c @ b'0'..=b'7', ..] => {
				out.push((a - b'0') << 6 | (b - b'0') << 3 | (c - b'0'));
				i += 4;
			}
			_ => {
				out.push(s[i]);
				i += 1;
			}
		}
	}
	out
}

impl Entry for Fstab {
	fn parse(line: &[u8], pool: &mut Pool) -> Option<Fstab> {
		let line = line.trim_ascii();
		if line.first().is_none_or(|c| *c == b'#') {
			return None;
		}
		let mut w = words(line).map(unescape);
		let mut next = || w.next().unwrap_or_default();
		let (spec, file, vfstype, ops) = (next(), next(), next(), next());
		let mut number = || core::str::from_utf8(&next()).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
		let (freq, passno) = (number(), number());
		// The order decides when there are several.
		let kinds: [&[u8]; 5] = [b"rw", b"rq", b"ro", b"sw", b"xx"];
		let kind = kinds.into_iter().find(|k| ops.split(|c| *c == b',').any(|o| o == *k)).unwrap_or(b"??");
		Some(Fstab {
			spec: pool.text(&spec),
			file: pool.text(&file),
			vfstype: pool.text(&vfstype),
			mntops: pool.text(&ops),
			kind: pool.text(kind),
			freq,
			passno,
		})
	}
}

static FSTAB: Db<Fstab> = Db::new(c"/etc/fstab");

#[unsafe(no_mangle)]
extern "C" fn setfsent() -> c_int {
	FSTAB.rewind();
	// SAFETY: a valid path.
	unsafe {
		let fd = musl::open(FSTAB.path.as_ptr(), 0o2000000);
		if fd < 0 {
			return 0;
		}
		musl::close(fd);
	}
	1
}
#[unsafe(no_mangle)]
extern "C" fn endfsent() {
	FSTAB.rewind()
}
#[unsafe(no_mangle)]
extern "C" fn getfsent() -> *mut Fstab {
	FSTAB.next()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn getfsspec(name: *const c_char) -> *mut Fstab {
	FSTAB.find(|f| same(f.spec, name))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn getfsfile(name: *const c_char) -> *mut Fstab {
	FSTAB.find(|f| same(f.file, name))
}

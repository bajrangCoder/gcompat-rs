//! The resolver functions that take an explicit state.
//!
//! musl keeps no state at all: every query reads /etc/resolv.conf. We fill the
//! caller's `struct __res_state` from the same file so that programs which look
//! into it, such as c-ares, see the truth.

use crate::util::bytes;
use crate::{abi, musl, util};
use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

#[repr(C)]
#[derive(Clone, Copy)]
struct SockaddrIn {
	family: u16,
	port: u16,
	addr: u32,
	zero: [u8; 8],
}

/// The public part of `struct __res_state` from <bits/types/res_state.h>.
#[repr(C)]
pub struct State {
	retrans: c_int,
	retry: c_int,
	options: c_ulong,
	nscount: c_int,
	servers: [SockaddrIn; 3],
	id: u16,
	search: [*mut c_char; 7],
	domain: [u8; 256],
	pfcode: c_ulong,
	/// ndots: 4 bits, nsort: 4 bits.
	ndots: u32,
	sort_list: [[u32; 2]; 10],
	hooks: [*mut c_void; 2],
	res_h_errno: c_int,
	vcsock: c_int,
	flags: u32,
	ext: [u64; 7],
}

abi::layout! {
	State = "struct __res_state" { options = "options", servers = "nsaddr_list", search = "dnsrch", ext = "_u" };
}

const RES_INIT: c_ulong = 1;
/// RES_INIT, RES_RECURSE, RES_DEFNAMES, RES_DNSRCH.
const RES_DEFAULT: c_ulong = 0x2c0;

/// `len` bytes of text into the domain buffer; returns where the next one goes.
fn put(domain: &mut [u8; 256], at: usize, name: &[u8]) -> Option<usize> {
	let end = at + name.len();
	domain.get_mut(at..end)?.copy_from_slice(name);
	*domain.get_mut(end)? = 0;
	Some(end + 1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __res_ninit(s: *mut State) -> c_int {
	let mut text = [0u8; 4096];
	// SAFETY: `s` is writable; all-zero is a valid State. The buffer is passed
	// with its size.
	let (s, n) = unsafe {
		s.write_bytes(0, 1);
		let fd = musl::open(c"/etc/resolv.conf".as_ptr(), 0o2000000);
		let n = if fd < 0 { 0 } else { musl::read(fd, text.as_mut_ptr().cast(), text.len()) };
		if fd >= 0 {
			musl::close(fd);
		}
		(&mut *s, n.max(0) as usize)
	};
	s.retrans = 5;
	s.retry = 2;
	s.options = RES_DEFAULT | RES_INIT;
	s.vcsock = -1;
	s.id = crate::random::arc4random() as u16;
	let mut ndots = 1;
	for line in text[..n].split(|&c| c == b'\n') {
		let line = line.split(|&c| c == b'#' || c == b';').next().unwrap_or(line);
		let mut words = line.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
		match words.next() {
			Some(b"nameserver") => {
				let v4 = words.next().and_then(|w| core::str::from_utf8(w).ok()).and_then(|w| w.parse::<core::net::Ipv4Addr>().ok());
				if let (Some(a), i @ 0..3) = (v4, s.nscount as usize) {
					s.servers[i] = SockaddrIn { family: 2, port: 53u16.to_be(), addr: u32::from_ne_bytes(a.octets()), zero: [0; 8] };
					s.nscount += 1;
				}
			}
			// The last of these lines wins.
			Some(b"search" | b"domain") => {
				s.search = [core::ptr::null_mut(); 7];
				let mut at = 0;
				for (i, w) in words.take(6).enumerate() {
					let Some(next) = put(&mut s.domain, at, w) else { break };
					s.search[i] = (&raw mut s.domain[at]).cast();
					at = next;
				}
			}
			Some(b"options") => {
				for w in words {
					let number = |p: &[u8]| {
						let v = w.strip_prefix(p)?;
						core::str::from_utf8(v).ok()?.parse::<u32>().ok()
					};
					if let Some(v) = number(b"ndots:") {
						ndots = v.min(15);
					} else if let Some(v) = number(b"timeout:") {
						s.retrans = v.clamp(1, 30) as c_int;
					} else if let Some(v) = number(b"attempts:") {
						s.retry = v.clamp(1, 5) as c_int;
					}
				}
			}
			_ => {}
		}
	}
	if s.nscount == 0 {
		// No (IPv4) server: the local host, as documented in resolv.conf(5).
		s.servers[0] = SockaddrIn { family: 2, port: 53u16.to_be(), addr: u32::from_ne_bytes([127, 0, 0, 1]), zero: [0; 8] };
		s.nscount = 1;
	}
	s.ndots = ndots;
	0
}

/// There is no socket to close and nothing on the heap.
#[unsafe(no_mangle)]
unsafe extern "C" fn __res_nclose(s: *mut State) {
	// SAFETY: `s` is a state that __res_ninit filled in.
	unsafe { (*s).options &= !RES_INIT }
}

/// Whether the program changed the servers or the timing after `__res_ninit`.
unsafe fn customised(s: &State) -> bool {
	let mut fresh = core::mem::MaybeUninit::<State>::uninit();
	// SAFETY: __res_ninit fills in every field.
	let fresh = unsafe {
		__res_ninit(fresh.as_mut_ptr());
		fresh.assume_init()
	};
	let key = |s: &State| (s.nscount, s.servers.map(|a| (a.family, a.port, a.addr)), s.retrans, s.retry);
	key(s) != key(&fresh)
}

struct Socket(c_int);

impl Drop for Socket {
	fn drop(&mut self) {
		// SAFETY: the descriptor is ours.
		unsafe { musl::close(self.0) };
	}
}

impl Socket {
	fn open(to: &SockaddrIn, kind: c_int) -> Option<Socket> {
		const CLOEXEC: c_int = 0o2000000;
		// SAFETY: `to` is a socket address of the given size.
		unsafe {
			let fd = musl::socket(2, kind | CLOEXEC, 0);
			if fd < 0 {
				return None;
			}
			let s = Socket(fd);
			(musl::connect(fd, (&raw const *to).cast(), size_of::<SockaddrIn>() as u32) == 0).then_some(s)
		}
	}
	fn send(&self, b: &[u8]) -> bool {
		const NOSIGNAL: c_int = 0x4000;
		// SAFETY: the buffer is passed with its size.
		unsafe { musl::send(self.0, b.as_ptr().cast(), b.len(), NOSIGNAL) == b.len() as isize }
	}
	/// What arrives next; `None` on an error or at the deadline.
	fn receive(&self, into: &mut [u8], until: i64) -> Option<usize> {
		let left = until - now_ms();
		let mut p = PollFd { fd: self.0, events: 1, revents: 0 };
		// SAFETY: one valid entry; the buffer is passed with its size.
		unsafe {
			if left <= 0 || musl::poll((&raw mut p).cast(), 1, left as c_int) <= 0 {
				return None;
			}
			usize::try_from(musl::recv(self.0, into.as_mut_ptr().cast(), into.len(), 0)).ok()
		}
	}
	fn receive_all(&self, into: &mut [u8], until: i64) -> Option<()> {
		let mut at = 0;
		while at < into.len() {
			at += self.receive(&mut into[at..], until).filter(|&n| n > 0)?;
		}
		Some(())
	}
}

#[repr(C)]
struct PollFd {
	fd: c_int,
	events: i16,
	revents: i16,
}

fn now_ms() -> i64 {
	let mut t = abi::Timespec { sec: 0, nsec: 0 };
	// SAFETY: `t` is writable; 1 is CLOCK_MONOTONIC.
	unsafe { musl::clock_gettime(1, &mut t) };
	t.sec * 1000 + t.nsec / 1_000_000
}

const HEADER: usize = 12;

/// Whether `answer` belongs to `query`: the same id and the same question.
fn answers(answer: &[u8], query: &[u8]) -> bool {
	const RESPONSE: u8 = 0x80;
	if answer.len() < HEADER || answer[..2] != query[..2] || answer[2] & RESPONSE == 0 {
		return false;
	}
	let mut end = HEADER;
	while let Some(&n) = query.get(end)
		&& n != 0
	{
		end += n as usize + 1;
	}
	// Servers may leave the question out of an error.
	let question = HEADER..(end + 5).min(query.len());
	answer[4..6] == [0, 0] || answer.get(question.clone()).is_some_and(|a| a.eq_ignore_ascii_case(&query[question]))
}

/// Asks one server. `Err` carries the error for errno.
fn ask(server: &SockaddrIn, query: &[u8], out: &mut [u8], ms: i64, mut tcp: bool, keep_short: bool) -> Result<usize, c_int> {
	const ETIMEDOUT: c_int = 110;
	const ECONNREFUSED: c_int = 111;
	const TRUNCATED: u8 = 2;
	let until = now_ms() + ms;
	let failed = || if now_ms() >= until { ETIMEDOUT } else { ECONNREFUSED };
	if !tcp {
		const DATAGRAM: c_int = 2;
		let s = Socket::open(server, DATAGRAM).filter(|s| s.send(query)).ok_or(ECONNREFUSED)?;
		loop {
			let n = s.receive(out, until).ok_or_else(failed)?;
			if answers(&out[..n], query) {
				if out[2] & TRUNCATED == 0 || keep_short {
					return Ok(n);
				}
				tcp = true;
				break;
			}
		}
	}
	debug_assert!(tcp);
	const STREAM: c_int = 1;
	let s = Socket::open(server, STREAM).ok_or(ECONNREFUSED)?;
	let mut size = (query.len() as u16).to_be_bytes();
	if !s.send(&size) || !s.send(query) {
		return Err(ECONNREFUSED);
	}
	s.receive_all(&mut size, until).ok_or_else(failed)?;
	let n = u16::from_be_bytes(size) as usize;
	let fits = n.min(out.len());
	s.receive_all(&mut out[..fits], until).ok_or_else(failed)?;
	if !answers(&out[..fits], query) {
		return Err(ECONNREFUSED);
	}
	if fits < n {
		out[2] |= TRUNCATED;
	}
	Ok(fits)
}

unsafe fn ready(s: *mut State) {
	// SAFETY: `s` is a valid state, initialised or zeroed.
	unsafe {
		if (*s).options & RES_INIT == 0 {
			__res_ninit(s);
		}
	}
}

/// musl sends to the servers in resolv.conf, also over IPv6, which the state
/// cannot hold. A program that put its own servers into the state gets those.
#[unsafe(no_mangle)]
unsafe extern "C" fn res_nsend(s: *mut State, msg: *const u8, len: c_int, out: *mut u8, n: c_int) -> c_int {
	const EINVAL: c_int = 22;
	const RES_USEVC: c_ulong = 8;
	const RES_IGNTC: c_ulong = 0x20;
	const SERVFAIL: u8 = 2;
	const NOTIMP: u8 = 4;
	const REFUSED: u8 = 5;
	// SAFETY: `s` is a valid state, `msg` has `len` bytes and `out` has `n`.
	unsafe {
		ready(s);
		if len < HEADER as c_int || len > u16::MAX as c_int || n < HEADER as c_int {
			util::set_errno(EINVAL);
			return -1;
		}
		if !customised(&*s) {
			return musl::res_send(msg, len, out, n);
		}
		let query = core::slice::from_raw_parts(msg, len as usize);
		let out = core::slice::from_raw_parts_mut(out, n as usize);
		let count = (*s).nscount.clamp(0, 3) as usize;
		let mut why = 111;
		let mut refused = None;
		for round in 0..(*s).retry.clamp(1, 10) {
			let ms = ((*s).retrans.clamp(1, 60) as i64 * 1000) << round.min(4);
			let ms = if round > 0 { (ms / count.max(1) as i64).max(1000) } else { ms };
			for server in &{ (*s).servers }[..count] {
				match ask(server, query, out, ms, (*s).options & RES_USEVC != 0, (*s).options & RES_IGNTC != 0) {
					Ok(n) if matches!(out[3] & 15, SERVFAIL | NOTIMP | REFUSED) => refused = Some(n),
					Ok(n) => return n as c_int,
					Err(e) => why = e,
				}
			}
			if let Some(n) = refused {
				return n as c_int;
			}
		}
		util::set_errno(why);
		-1
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn res_nmkquery(
	s: *mut State,
	op: c_int,
	name: *const c_char,
	class: c_int,
	kind: c_int,
	data: *const u8,
	len: c_int,
	new: *const u8,
	out: *mut u8,
	n: c_int,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		ready(s);
		musl::res_mkquery(op, name, class, kind, data, len, new, out, n)
	}
}

const HOST_NOT_FOUND: c_int = 1;
const TRY_AGAIN: c_int = 2;
const NO_RECOVERY: c_int = 3;
const NO_DATA: c_int = 4;

/// Sends one question. Without an answer record the result is -1 and
/// `h_errno`, here and in the state, says why.
#[unsafe(no_mangle)]
unsafe extern "C" fn res_nquery(s: *mut State, name: *const c_char, class: c_int, kind: c_int, out: *mut u8, n: c_int) -> c_int {
	let mut query = [0u8; 280];
	// SAFETY: `s` is a valid state and `out` has `n` bytes; the query buffer is
	// passed with its size.
	unsafe {
		let fail = |why| {
			(*s).res_h_errno = why;
			*musl::__h_errno_location() = why;
			-1
		};
		let none = core::ptr::null();
		let len = res_nmkquery(s, 0, name, class, kind, none, 0, none, query.as_mut_ptr(), query.len() as c_int);
		if len < 0 {
			return fail(NO_RECOVERY);
		}
		let r = res_nsend(s, query.as_ptr(), len, out, n);
		if r < HEADER as c_int {
			return fail(TRY_AGAIN);
		}
		match (*out.add(3) & 15, [*out.add(6), *out.add(7)]) {
			(0, [0, 0]) => fail(NO_DATA),
			(0, _) => {
				(*s).res_h_errno = 0;
				r
			}
			(2, _) => fail(TRY_AGAIN),
			(3, _) => fail(HOST_NOT_FOUND),
			_ => fail(NO_RECOVERY),
		}
	}
}

/// Asks for `name.domain`, or for `name` alone when there is no domain.
#[unsafe(no_mangle)]
unsafe extern "C" fn res_nquerydomain(
	s: *mut State,
	name: *const c_char,
	domain: *const c_char,
	class: c_int,
	kind: c_int,
	out: *mut u8,
	n: c_int,
) -> c_int {
	const EMSGSIZE: c_int = 90;
	let mut full = [0u8; 512];
	// SAFETY: both names are C strings; the buffer is passed with its size.
	unsafe {
		if domain.is_null() {
			return res_nquery(s, name, class, kind, out, n);
		}
		let len = crate::printf::snprintf(full.as_mut_ptr().cast(), full.len(), c"%s.%s".as_ptr(), name, domain);
		if len < 0 || len as usize >= full.len() {
			(*s).res_h_errno = NO_RECOVERY;
			util::set_errno(EMSGSIZE);
			return -1;
		}
		res_nquery(s, full.as_ptr().cast(), class, kind, out, n)
	}
}

/// Tries the name with each search domain. Names with enough dots go out
/// unchanged first, the others last.
#[unsafe(no_mangle)]
unsafe extern "C" fn res_nsearch(s: *mut State, name: *const c_char, class: c_int, kind: c_int, out: *mut u8, n: c_int) -> c_int {
	// SAFETY: `name` is a C string, `out` has `n` bytes, and `s` points at a
	// state whose search list ends with a null.
	unsafe {
		ready(s);
		let b = bytes(name);
		if b.ends_with(b".") || b.is_empty() {
			return res_nquery(s, name, class, kind, out, n);
		}
		let alone = b.iter().filter(|&&c| c == b'.').count() >= ((*s).ndots & 15) as usize;
		let null = core::ptr::null();
		let listed = (*s).search;
		let domains = listed.iter().take_while(|d| !d.is_null()).map(|&d| d.cast_const());
		let mut no_data = false;
		for d in alone.then_some(null).into_iter().chain(domains).chain((!alone).then_some(null)) {
			let r = res_nquerydomain(s, name, d, class, kind, out, n);
			if r > 0 {
				return r;
			}
			match (*s).res_h_errno {
				NO_DATA => no_data = true,
				HOST_NOT_FOUND => {}
				_ => return -1,
			}
		}
		if no_data {
			(*s).res_h_errno = NO_DATA;
			*musl::__h_errno_location() = NO_DATA;
		}
		-1
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __res_search(name: *const c_char, class: c_int, kind: c_int, out: *mut u8, n: c_int) -> c_int {
	let mut s = core::mem::MaybeUninit::<State>::uninit();
	// SAFETY: __res_ninit fills the state; the rest is the caller's duty.
	unsafe {
		__res_ninit(s.as_mut_ptr());
		res_nsearch(s.as_mut_ptr(), name, class, kind, out, n)
	}
}

// ---- Looking into messages -------------------------------------------------------

/// The questions of a message, as (name, type, class). `None` ends a list that
/// is damaged.
fn questions(msg: &[u8]) -> impl Iterator<Item = Option<(alloc::vec::Vec<u8>, u16, u16)>> {
	let count = msg.get(4..6).map_or(0, |c| u16::from_be_bytes([c[0], c[1]]));
	let mut at = HEADER;
	(0..count).map(move |_| {
		let (name, n) = crate::nsname::expand(msg, at)?;
		let rest = msg.get(at + n..at + n + 4)?;
		at += n + 4;
		Some((name, u16::from_be_bytes([rest[0], rest[1]]), u16::from_be_bytes([rest[2], rest[3]])))
	})
}

/// # Safety
/// Both point into one message.
unsafe fn message<'a>(from: *const u8, end: *const u8) -> &'a [u8] {
	// SAFETY: as described.
	unsafe { core::slice::from_raw_parts(from, (end as usize).saturating_sub(from as usize)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __res_nameinquery(name: *const c_char, kind: c_int, class: c_int, buf: *const u8, end: *const u8) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		for q in questions(message(buf, end)) {
			let Some((n, k, c)) = q else { return -1 };
			let Some(n) = crate::nsname::to_text(&n) else { return -1 };
			if k as c_int == kind && c as c_int == class && crate::nsname::same_name(&n, bytes(name)) {
				return 1;
			}
		}
	}
	0
}

/// Whether two messages ask the same.
#[unsafe(no_mangle)]
unsafe extern "C" fn __res_queriesmatch(a: *const u8, a_end: *const u8, b: *const u8, b_end: *const u8) -> c_int {
	const UPDATE: u8 = 5;
	// SAFETY: passed on to the caller.
	let (a, b) = unsafe { (message(a, a_end), message(b, b_end)) };
	if a.len() < HEADER || b.len() < HEADER {
		return -1;
	}
	let opcode = |m: &[u8]| m[2] >> 3 & 15;
	if opcode(a) == UPDATE && opcode(b) == UPDATE {
		return 1;
	}
	if a[4..6] != b[4..6] {
		return 0;
	}
	for q in questions(a) {
		let Some((name, kind, class)) = q else { return -1 };
		if !questions(b).flatten().any(|(n, k, c)| k == kind && c == class && n.eq_ignore_ascii_case(&name)) {
			return 0;
		}
	}
	1
}

#[unsafe(no_mangle)]
extern "C" fn __res_randomid() -> c_uint {
	crate::random::arc4random() & 0xffff
}

/// Whether an answer came from one of the servers in /etc/resolv.conf.
#[unsafe(no_mangle)]
unsafe extern "C" fn __res_isourserver(from: *const SockaddrIn) -> c_int {
	let mut s = core::mem::MaybeUninit::<State>::uninit();
	// SAFETY: __res_ninit fills the state; `from` is a socket address of at
	// least this size.
	unsafe {
		__res_ninit(s.as_mut_ptr());
		let s = s.assume_init();
		let from = &*from;
		let known = s.servers[..s.nscount.clamp(0, 3) as usize].iter();
		(from.family == 2 && { known }.any(|k| k.port == from.port && (k.addr == from.addr || k.addr == 0))) as c_int
	}
}

/// No socket stays open between queries.
#[unsafe(no_mangle)]
extern "C" fn __res_close() {}

/// Looks a name up in the file that HOSTALIASES names. Its lines are an alias
/// and the real name.
#[unsafe(no_mangle)]
unsafe extern "C" fn __res_hostalias(s: *const State, name: *const c_char, out: *mut c_char, n: usize) -> *const c_char {
	const RES_NOALIASES: c_ulong = 0x1000;
	let null = core::ptr::null();
	// SAFETY: `s` is null or a valid state, `name` a C string, and `out` has
	// `n` bytes; getenv returns null or a C string.
	unsafe {
		if n == 0 || s.as_ref().is_some_and(|s| s.options & RES_NOALIASES != 0) {
			return null;
		}
		let file = musl::getenv(c"HOSTALIASES".as_ptr());
		if file.is_null() || musl::getauxval(AT_SECURE) != 0 {
			return null;
		}
		let text = crate::files::read(core::ffi::CStr::from_ptr(file));
		for line in text.split(|c| *c == b'\n') {
			let mut w = line.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
			if let (Some(alias), Some(real)) = (w.next(), w.next())
				&& alias.eq_ignore_ascii_case(bytes(name))
			{
				let k = real.len().min(n - 1);
				core::ptr::copy_nonoverlapping(real.as_ptr(), out.cast(), k);
				*out.add(k) = 0;
				return out;
			}
		}
	}
	null
}
const AT_SECURE: c_ulong = 23;

#[unsafe(no_mangle)]
unsafe extern "C" fn __hostalias(name: *const c_char) -> *const c_char {
	static mut RESULT: [c_char; 1025] = [0; 1025];
	// SAFETY: the static result is what the function is documented to use.
	unsafe { __res_hostalias(core::ptr::null(), name, (&raw mut RESULT).cast(), 1025) }
}

//! `fmtmsg`, with the severities that `addseverity` and SEV_LEVEL add. musl
//! knows the five standard ones only.

use crate::musl;
use crate::util::{Lock, bytes};
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_long};

const MM_OK: c_int = 0;
const MM_NOTOK: c_int = -1;
const MM_NOMSG: c_int = 1;
const MM_NOCON: c_int = 4;
const MM_PRINT: c_long = 0x100;
const MM_CONSOLE: c_long = 0x200;
/// The last severity of the standard, MM_INFO.
const LAST: c_int = 4;

struct Added {
	lock: Lock,
	list: UnsafeCell<Vec<(c_int, *const c_char)>>,
}
// SAFETY: the list is only touched under the lock.
unsafe impl Sync for Added {}
static ADDED: Added = Added { lock: Lock::new(), list: UnsafeCell::new(Vec::new()) };

/// The string is kept, not copied. A null string takes the severity away.
#[unsafe(no_mangle)]
extern "C" fn addseverity(level: c_int, name: *const c_char) -> c_int {
	if level <= LAST {
		return MM_NOTOK;
	}
	let _g = ADDED.lock.lock();
	// SAFETY: under the lock.
	let list = unsafe { &mut *ADDED.list.get() };
	let at = list.iter().position(|s| s.0 == level);
	match (at, name.is_null()) {
		(Some(i), true) => drop(list.swap_remove(i)),
		(Some(i), false) => list[i].1 = name,
		(None, true) => return MM_NOTOK,
		(None, false) => list.push((level, name)),
	}
	MM_OK
}

/// The name of a severity: `Some("")` for none, `None` for an unknown one.
fn severity(level: c_int) -> Option<Vec<u8>> {
	let known: &[u8] = match level {
		0 => b"",
		1 => b"HALT",
		2 => b"ERROR",
		3 => b"WARNING",
		4 => b"INFO",
		_ => {
			let _g = ADDED.lock.lock();
			// SAFETY: under the lock; the strings are the program's to keep.
			unsafe {
				if let Some(s) = (*ADDED.list.get()).iter().find(|s| s.0 == level) {
					return Some(bytes(s.1).to_vec());
				}
				// SEV_LEVEL=level,keyword,text:...
				let v = musl::getenv(c"SEV_LEVEL".as_ptr());
				if v.is_null() {
					return None;
				}
				return bytes(v).split(|c| *c == b':').find_map(|d| {
					let mut parts = d.splitn(3, |c| *c == b',');
					let n = core::str::from_utf8(parts.next()?).ok()?.parse::<c_int>().ok()?;
					let text = parts.nth(1)?;
					(n == level).then(|| text.to_vec())
				});
			}
		}
	};
	Some(known.to_vec())
}

/// Which parts MSGVERB asks for on standard error. Anything it does not know
/// means all of them.
fn wanted() -> [bool; 5] {
	const NAMES: [&[u8]; 5] = [b"label", b"severity", b"text", b"action", b"tag"];
	let mut on = [false; 5];
	// SAFETY: getenv returns null or a C string.
	unsafe {
		let v = musl::getenv(c"MSGVERB".as_ptr());
		if v.is_null() || *v == 0 {
			return [true; 5];
		}
		for w in bytes(v).split(|c| *c == b':') {
			match NAMES.iter().position(|n| *n == w) {
				Some(i) => on[i] = true,
				None => return [true; 5],
			}
		}
	}
	on
}

/// Observed on glibc: `label: SEVERITY: text`, then on a line of its own
/// `TO FIX: action  tag`. Separators appear only between parts that are there.
fn compose(parts: &[Option<&[u8]>; 5], on: [bool; 5]) -> Vec<u8> {
	let p: [Option<&[u8]>; 5] = core::array::from_fn(|i| parts[i].filter(|_| on[i]));
	let mut out = Vec::new();
	for i in 0..5 {
		let Some(s) = p[i] else { continue };
		if i == 3 {
			out.extend_from_slice(b"TO FIX: ");
		}
		out.extend_from_slice(s);
		if p[i + 1..].iter().any(|s| s.is_some()) {
			out.extend_from_slice([&b": "[..], b": ", b"\n", b"  "][i]);
		}
	}
	out.push(b'\n');
	out
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fmtmsg(
	class: c_long,
	label: *const c_char,
	level: c_int,
	text: *const c_char,
	action: *const c_char,
	tag: *const c_char,
) -> c_int {
	// SAFETY: each string is null or a C string.
	unsafe {
		let part = |s: *const c_char| if s.is_null() { None } else { Some(bytes(s)) };
		if let Some(l) = part(label) {
			// Up to 10 bytes, a colon, up to 14 bytes.
			let Some(at) = l.iter().position(|c| *c == b':') else { return MM_NOTOK };
			if at > 10 || l.len() - at - 1 > 14 {
				return MM_NOTOK;
			}
		}
		let Some(name) = severity(level) else { return MM_NOTOK };
		let parts = [part(label), if level == 0 { None } else { Some(&name[..]) }, part(text), part(action), part(tag)];
		let mut result = MM_OK;
		let mut asked = 0;
		if class & MM_PRINT != 0 {
			asked += 1;
			let m = compose(&parts, wanted());
			if musl::write(2, m.as_ptr().cast(), m.len()) != m.len() as isize {
				result |= MM_NOMSG;
			}
		}
		if class & MM_CONSOLE != 0 {
			asked += 1;
			const FLAGS: c_int = 0o2000401;
			let m = compose(&parts, [true; 5]);
			let fd = musl::open(c"/dev/console".as_ptr(), FLAGS);
			if fd < 0 || musl::write(fd, m.as_ptr().cast(), m.len()) != m.len() as isize {
				result |= MM_NOCON;
			}
			if fd >= 0 {
				musl::close(fd);
			}
		}
		// Nothing at all got out.
		if asked == 2 && result == MM_NOMSG | MM_NOCON { MM_NOTOK } else { result }
	}
}

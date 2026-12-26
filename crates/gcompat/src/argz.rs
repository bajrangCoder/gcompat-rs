//! `argz` and `envz`: string lists stored as one block with NUL separators.

use crate::musl;
use crate::util::bytes;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_uint};

const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;

type Text = *mut *mut c_char;

/// The current content of the list as a slice.
unsafe fn view<'a>(z: *const c_char, len: usize) -> &'a [u8] {
	// SAFETY: the caller passes a block of `len` bytes, or null with zero.
	unsafe { if z.is_null() { &[] } else { core::slice::from_raw_parts(z.cast(), len) } }
}

/// Replace the list's block with new content.
unsafe fn store(argz: Text, len: *mut usize, new: &[u8]) -> c_int {
	// SAFETY: `*argz` is null or came from malloc. `new` never points into it.
	unsafe {
		if new.is_empty() {
			musl::free((*argz).cast());
			*argz = core::ptr::null_mut();
		} else {
			let p = musl::realloc((*argz).cast(), new.len()).cast::<u8>();
			if p.is_null() {
				return ENOMEM;
			}
			core::ptr::copy_nonoverlapping(new.as_ptr(), p, new.len());
			*argz = p.cast();
		}
		*len = new.len();
	}
	0
}

fn join(parts: &[&[u8]]) -> Option<Vec<u8>> {
	let mut v = Vec::new();
	v.try_reserve_exact(parts.iter().map(|p| p.len()).sum()).ok()?;
	for p in parts {
		v.extend_from_slice(p);
	}
	Some(v)
}

/// The string at `s` with its terminator.
unsafe fn with_nul<'a>(s: *const c_char) -> &'a [u8] {
	// SAFETY: `s` is a C string, so the byte after its content is the NUL.
	unsafe { core::slice::from_raw_parts(s.cast(), bytes(s).len() + 1) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_append(argz: Text, len: *mut usize, buf: *const c_char, n: usize) -> c_int {
	if n == 0 {
		return 0;
	}
	// SAFETY: the caller passes a valid list and `n` bytes.
	unsafe {
		match join(&[view(*argz, *len), view(buf, n)]) {
			Some(v) => store(argz, len, &v),
			None => ENOMEM,
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_add(argz: Text, len: *mut usize, s: *const c_char) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { argz_append(argz, len, s, with_nul(s).len()) }
}

/// Splits at `sep`. Empty pieces are dropped, but as observed on glibc a
/// separator at the very end leaves one empty string.
fn split(s: &[u8], sep: c_int) -> Option<Vec<u8>> {
	let mut v = Vec::new();
	v.try_reserve_exact(s.len() + 1).ok()?;
	for &c in s {
		if c != sep as u8 {
			v.push(c);
		} else if v.last().is_some_and(|&l| l != 0) {
			v.push(0);
		}
	}
	if !s.is_empty() {
		v.push(0);
	}
	Some(v)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_add_sep(argz: Text, len: *mut usize, s: *const c_char, sep: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		match split(bytes(s), sep) {
			Some(v) => argz_append(argz, len, v.as_ptr().cast(), v.len()),
			None => ENOMEM,
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_create_sep(s: *const c_char, sep: c_int, argz: Text, len: *mut usize) -> c_int {
	// SAFETY: both results are writable; they start out empty.
	unsafe {
		*argz = core::ptr::null_mut();
		*len = 0;
		argz_add_sep(argz, len, s, sep)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_create(argv: *const *mut c_char, argz: Text, len: *mut usize) -> c_int {
	// SAFETY: argv is a null-terminated array of C strings.
	unsafe {
		*argz = core::ptr::null_mut();
		*len = 0;
		let mut v = Vec::new();
		let mut p = argv;
		while !(*p).is_null() {
			let s = with_nul(*p);
			if v.try_reserve(s.len()).is_err() {
				return ENOMEM;
			}
			v.extend_from_slice(s);
			p = p.add(1);
		}
		store(argz, len, &v)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_count(argz: *const c_char, len: usize) -> usize {
	// SAFETY: passed on to the caller.
	unsafe { view(argz, len) }.iter().filter(|&&c| c == 0).count()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_extract(argz: *mut c_char, len: usize, argv: *mut *mut c_char) {
	// SAFETY: argv has room for argz_count entries and a null.
	unsafe {
		let mut out = argv;
		let mut at = 0;
		while at < len {
			*out = argz.add(at);
			out = out.add(1);
			at += with_nul(argz.add(at)).len();
		}
		*out = core::ptr::null_mut();
	}
}

/// Every separator but the last becomes `sep`.
#[unsafe(no_mangle)]
unsafe extern "C" fn argz_stringify(argz: *mut c_char, len: usize, sep: c_int) {
	for i in 0..len.saturating_sub(1) {
		// SAFETY: `i` is inside the block.
		unsafe {
			let p = argz.add(i);
			if *p == 0 {
				*p = sep as c_char;
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_next(argz: *const c_char, len: usize, entry: *const c_char) -> *mut c_char {
	// SAFETY: `entry` is null or points into the list.
	unsafe {
		if entry.is_null() {
			return if len > 0 { argz.cast_mut() } else { core::ptr::null_mut() };
		}
		let next = entry.add(with_nul(entry).len());
		if (next as usize) < argz as usize + len { next.cast_mut() } else { core::ptr::null_mut() }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_delete(argz: Text, len: *mut usize, entry: *mut c_char) {
	if entry.is_null() {
		return;
	}
	// SAFETY: `entry` points into the list; the tail moves down over it.
	unsafe {
		let n = with_nul(entry).len();
		let at = entry as usize - *argz as usize;
		*len -= n;
		core::ptr::copy(entry.add(n), entry, *len - at);
		if *len == 0 {
			musl::free((*argz).cast());
			*argz = core::ptr::null_mut();
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_insert(argz: Text, len: *mut usize, before: *mut c_char, s: *const c_char) -> c_int {
	// SAFETY: `before` is null or points into the list.
	unsafe {
		if before.is_null() {
			return argz_add(argz, len, s);
		}
		let Some(mut at) = (before as usize).checked_sub(*argz as usize).filter(|&a| a < *len) else {
			return EINVAL;
		};
		let old = view(*argz, *len);
		// In the middle of an entry means in front of that entry.
		while at > 0 && old[at - 1] != 0 {
			at -= 1;
		}
		match join(&[&old[..at], with_nul(s), &old[at..]]) {
			Some(v) => store(argz, len, &v),
			None => ENOMEM,
		}
	}
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
	hay.windows(needle.len()).position(|w| w == needle)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argz_replace(argz: Text, len: *mut usize, s: *const c_char, with: *const c_char, count: *mut c_uint) -> c_int {
	// SAFETY: the caller passes a valid list and C strings; `count` may be null.
	unsafe {
		let (s, with) = (bytes(s), bytes(with));
		if s.is_empty() {
			return 0;
		}
		let mut rest = view(*argz, *len);
		let mut v = Vec::new();
		// glibc counts the strings it changed, not the places.
		let mut n = 0;
		let mut same = false;
		while let Some(i) = find(rest, s) {
			same &= !rest[..i].contains(&0);
			if v.try_reserve(i + with.len()).is_err() {
				return ENOMEM;
			}
			v.extend_from_slice(&rest[..i]);
			v.extend_from_slice(with);
			rest = &rest[i + s.len()..];
			n += !same as c_uint;
			same = true;
		}
		if n == 0 {
			return 0;
		}
		if v.try_reserve(rest.len()).is_err() {
			return ENOMEM;
		}
		v.extend_from_slice(rest);
		if !count.is_null() {
			*count += n;
		}
		store(argz, len, &v)
	}
}

/// The entry called `name`, with or without a value.
#[unsafe(no_mangle)]
unsafe extern "C" fn envz_entry(envz: *const c_char, len: usize, name: *const c_char) -> *mut c_char {
	// SAFETY: the caller passes a valid list and C string.
	unsafe {
		let name = key(bytes(name));
		let mut e = argz_next(envz, len, core::ptr::null());
		while !e.is_null() {
			if key(bytes(e)) == name {
				return e;
			}
			e = argz_next(envz, len, e);
		}
	}
	core::ptr::null_mut()
}

fn key(s: &[u8]) -> &[u8] {
	s.split(|&c| c == b'=').next().unwrap_or(s)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn envz_get(envz: *const c_char, len: usize, name: *const c_char) -> *mut c_char {
	// SAFETY: passed on to the caller.
	unsafe {
		let e = envz_entry(envz, len, name);
		if e.is_null() {
			return e;
		}
		match bytes(e).iter().position(|&c| c == b'=') {
			Some(i) => e.add(i + 1),
			None => core::ptr::null_mut(),
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn envz_remove(envz: Text, len: *mut usize, name: *const c_char) {
	// SAFETY: passed on to the caller.
	unsafe { argz_delete(envz, len, envz_entry(*envz, *len, name)) }
}

/// A null value adds the bare name, which counts as "removed" when merging.
#[unsafe(no_mangle)]
unsafe extern "C" fn envz_add(envz: Text, len: *mut usize, name: *const c_char, value: *const c_char) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		envz_remove(envz, len, name);
		if value.is_null() {
			return argz_add(envz, len, name);
		}
		match join(&[bytes(name), b"=", with_nul(value)]) {
			Some(v) => argz_append(envz, len, v.as_ptr().cast(), v.len()),
			None => ENOMEM,
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn envz_merge(envz: Text, len: *mut usize, other: *const c_char, n: usize, replace: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		let mut e = argz_next(other, n, core::ptr::null());
		while !e.is_null() {
			let old = envz_entry(*envz, *len, e);
			if old.is_null() || replace != 0 {
				argz_delete(envz, len, old);
				let r = argz_add(envz, len, e);
				if r != 0 {
					return r;
				}
			}
			e = argz_next(other, n, e);
		}
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn envz_strip(envz: Text, len: *mut usize) {
	// SAFETY: passed on to the caller.
	unsafe {
		let mut at = 0;
		while at < *len {
			let e = (*envz).add(at);
			if bytes(e).contains(&b'=') {
				at += with_nul(e).len();
			} else {
				argz_delete(envz, len, e);
			}
		}
	}
}

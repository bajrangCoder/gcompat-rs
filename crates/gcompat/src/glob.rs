//! `glob` with glibc's extra flags on top of musl's.

use crate::next::next;
use crate::util::bytes;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_void};

const GLOB_NOCHECK: c_int = 1 << 4;
const GLOB_APPEND: c_int = 1 << 5;
const GLOB_NOESCAPE: c_int = 1 << 6;
const GLOB_MAGCHAR: c_int = 1 << 8;
const GLOB_ALTDIRFUNC: c_int = 1 << 9;
const GLOB_BRACE: c_int = 1 << 10;
const GLOB_NOMAGIC: c_int = 1 << 11;
const GLOB_ONLYDIR: c_int = 1 << 13;
const GLOB_NOMATCH: c_int = 3;
const GLOB_NOSYS: c_int = 4;

/// `glob_t` with glibc's names; musl keeps the rest as padding.
#[repr(C)]
pub struct Glob {
	pathc: usize,
	pathv: *mut *mut c_char,
	offs: usize,
	flags: c_int,
	hooks: [*mut c_void; 5],
}

crate::abi::layout! {
	Glob = "glob_t" { pathc = "gl_pathc", pathv = "gl_pathv", offs = "gl_offs" };
}

type OnError = Option<unsafe extern "C" fn(*const c_char, c_int) -> c_int>;
type GlobFn = unsafe extern "C" fn(*const c_char, c_int, OnError, *mut Glob) -> c_int;

fn has_magic(p: &[u8], escapes: bool) -> bool {
	let mut it = p.iter();
	while let Some(c) = it.next() {
		match c {
			b'\\' if escapes => {
				it.next();
			}
			b'*' | b'?' | b'[' => return true,
			_ => {}
		}
	}
	false
}

/// The first `{a,b}` group that is not `{}`: its start, its pieces and the
/// position after it.
fn group(p: &[u8], escapes: bool) -> Option<(usize, Vec<&[u8]>, usize)> {
	let mut start = 0;
	while start < p.len() {
		match p[start] {
			b'\\' if escapes => start += 1,
			b'{' if p.get(start + 1) == Some(&b'}') => start += 1,
			b'{' => {
				let mut pieces = Vec::new();
				let (mut depth, mut from, mut i) = (0, start + 1, start + 1);
				while i < p.len() {
					match p[i] {
						b'\\' if escapes => i += 1,
						b'{' => depth += 1,
						b'}' if depth > 0 => depth -= 1,
						b',' if depth == 0 => {
							pieces.push(&p[from..i]);
							from = i + 1;
						}
						b'}' => {
							pieces.push(&p[from..i]);
							return Some((start, pieces, i + 1));
						}
						_ => {}
					}
					i += 1;
				}
				// No closing brace: the text stands for itself.
				return None;
			}
			_ => {}
		}
		start += 1;
	}
	None
}

/// All patterns that the braces stand for, in order, as C strings.
fn expand(p: &[u8], escapes: bool, out: &mut Vec<Vec<u8>>) {
	match group(p, escapes) {
		None => {
			let mut v = p.to_vec();
			v.push(0);
			out.push(v);
		}
		Some((start, pieces, end)) => {
			for piece in pieces {
				expand(&[&p[..start], piece, &p[end..]].concat(), escapes, out);
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn glob(pattern: *const c_char, flags: c_int, on_error: OnError, g: *mut Glob) -> c_int {
	const OURS: c_int = GLOB_BRACE | GLOB_NOMAGIC | GLOB_ALTDIRFUNC | GLOB_ONLYDIR | GLOB_MAGCHAR;
	let glob = next!(glob: GlobFn);
	// SAFETY: passed on to the caller.
	unsafe {
		if flags & OURS == 0 {
			return glob(pattern, flags, on_error, g);
		}
		// Directory functions supplied by the program would be ignored.
		if flags & GLOB_ALTDIRFUNC != 0 {
			return GLOB_NOSYS;
		}
		let p = bytes(pattern);
		let escapes = flags & GLOB_NOESCAPE == 0;
		let magic = has_magic(p, escapes);
		let mut plain = flags & !OURS;
		let mut all = Vec::new();
		if flags & GLOB_BRACE != 0 {
			expand(p, escapes, &mut all);
		}
		let r = if all.len() < 2 && (all.is_empty() || all[0][..all[0].len() - 1] == *p) {
			// GLOB_NOMAGIC returns a pattern without wildcards as it is.
			if flags & GLOB_NOMAGIC != 0 && !magic {
				plain |= GLOB_NOCHECK;
			}
			// GLOB_ONLYDIR is only a hint; more than directories may match.
			glob(pattern, plain, on_error, g)
		} else {
			let mut found = false;
			let mut error = 0;
			for one in &all {
				let append = if found { GLOB_APPEND } else { 0 };
				match glob(one.as_ptr().cast(), plain & !GLOB_NOCHECK | append, on_error, g) {
					0 => found = true,
					GLOB_NOMATCH => {}
					e => {
						error = e;
						break;
					}
				}
			}
			if error != 0 {
				error
			} else if found {
				0
			} else if flags & GLOB_NOCHECK != 0 || (flags & GLOB_NOMAGIC != 0 && !magic) {
				glob(pattern, plain | GLOB_NOCHECK, on_error, g)
			} else {
				GLOB_NOMATCH
			}
		};
		(*g).flags = flags | if magic { GLOB_MAGCHAR } else { 0 };
		r
	}
}

/// Whether a pattern has wildcards.
#[unsafe(no_mangle)]
unsafe extern "C" fn glob_pattern_p(p: *const c_char, escapes: c_int) -> c_int {
	// SAFETY: `p` is a C string. An unclosed bracket is no wildcard.
	let p = unsafe { bytes(p) };
	let mut open = false;
	let mut i = 0;
	while i < p.len() {
		match p[i] {
			b'*' | b'?' => return 1,
			b'\\' if escapes != 0 => i += 1,
			b'[' => open = true,
			b']' if open => return 1,
			_ => {}
		}
		i += 1;
	}
	0
}

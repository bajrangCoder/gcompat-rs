//! `register_printf_specifier` and the printf family that honours it.
//!
//! Until a program registers something, every call goes straight to musl. After
//! that, only formats that use a registered conversion are handled here: we walk
//! the format, give the program's own conversions to its functions and each
//! standard one to musl.

use crate::next::next;
use crate::{musl, util};
use alloc::vec::Vec;
use core::ffi::{VaList, c_char, c_int, c_long, c_uint, c_void};
use core::sync::atomic::{AtomicBool, Ordering::*};

type File = c_void;

/// `struct printf_info` from <printf.h>.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Info {
	pub prec: c_int,
	pub width: c_int,
	pub spec: i32,
	/// Bit fields, in this order: long double, short, long, alt, space, left,
	/// showsign, group, extra, char, wide, i18n, binary128.
	pub flags: u16,
	user: u16,
	pub pad: i32,
}

crate::abi::layout! {
	Info = "struct printf_info" {};
}

pub const LONG_DOUBLE: u16 = 1;
const SHORT: u16 = 1 << 1;
const LONG: u16 = 1 << 2;
const ALT: u16 = 1 << 3;
pub const SPACE: u16 = 1 << 4;
pub const LEFT: u16 = 1 << 5;
pub const SHOWSIGN: u16 = 1 << 6;
const GROUP: u16 = 1 << 7;
const CHAR: u16 = 1 << 9;

type Print = unsafe extern "C" fn(*mut File, *const Info, *const *const c_void) -> c_int;
type SizeInfo = unsafe extern "C" fn(*const Info, usize, *mut c_int, *mut c_int) -> c_int;
type ArgInfo = unsafe extern "C" fn(*const Info, usize, *mut c_int) -> c_int;

#[derive(Clone, Copy)]
enum Args {
	Sized(SizeInfo),
	Plain(ArgInfo),
}

static ANY: AtomicBool = AtomicBool::new(false);
static TABLE_LOCK: util::Lock = util::Lock::new();
static mut TABLE: [Option<(Print, Args)>; 256] = [None; 256];

fn lookup(c: u8) -> Option<(Print, Args)> {
	let _g = TABLE_LOCK.lock();
	// SAFETY: only accessed under the lock.
	unsafe { TABLE[c as usize] }
}

fn register(c: c_int, f: Option<Print>, a: Option<Args>) -> c_int {
	const EINVAL: c_int = 22;
	let Ok(c) = u8::try_from(c) else { return util::fail(EINVAL) };
	let _g = TABLE_LOCK.lock();
	// SAFETY: as above.
	unsafe { TABLE[c as usize] = f.zip(a) };
	ANY.store(true, Release);
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn register_printf_specifier(c: c_int, f: Option<Print>, a: Option<SizeInfo>) -> c_int {
	register(c, f, a.map(Args::Sized))
}

/// The form from before glibc 2.10, without argument sizes.
#[unsafe(no_mangle)]
unsafe extern "C" fn register_printf_function(c: c_int, f: Option<Print>, a: Option<ArgInfo>) -> c_int {
	register(c, f, a.map(Args::Plain))
}

/// One conversion of a format.
struct Directive {
	info: Info,
	/// Width or precision comes from an argument.
	star: (bool, bool),
	positional: bool,
	end: usize,
}

/// Parses the conversion whose `%` is at `at`.
fn directive(f: &[u8], at: usize) -> Option<Directive> {
	let mut i = at + 1;
	let get = |i: usize| f.get(i).copied().unwrap_or(0);
	let mut d = Directive { info: Info { prec: -1, pad: b' ' as i32, ..Info::default() }, star: (false, false), positional: false, end: 0 };
	let number = |i: &mut usize| {
		let mut v: c_int = 0;
		while get(*i).is_ascii_digit() {
			v = v.saturating_mul(10).saturating_add((get(*i) - b'0') as c_int);
			*i += 1;
		}
		v
	};
	let mut j = i;
	if number(&mut j) > 0 && get(j) == b'$' {
		d.positional = true;
		i = j + 1;
	}
	loop {
		match get(i) {
			b'-' => d.info.flags |= LEFT,
			b'+' => d.info.flags |= SHOWSIGN,
			b' ' => d.info.flags |= SPACE,
			b'#' => d.info.flags |= ALT,
			b'\'' => d.info.flags |= GROUP,
			b'0' => d.info.pad = b'0' as i32,
			_ => break,
		}
		i += 1;
	}
	if get(i) == b'*' {
		d.star.0 = true;
		i += 1;
	} else {
		d.info.width = number(&mut i);
	}
	if get(i) == b'.' {
		i += 1;
		if get(i) == b'*' {
			d.star.1 = true;
			i += 1;
		} else {
			d.info.prec = number(&mut i);
		}
	}
	loop {
		match get(i) {
			b'h' if d.info.flags & SHORT != 0 => d.info.flags = d.info.flags & !SHORT | CHAR,
			b'h' => d.info.flags |= SHORT,
			b'l' if d.info.flags & LONG != 0 => d.info.flags = d.info.flags & !LONG | LONG_DOUBLE,
			b'l' | b'z' | b't' | b'j' => d.info.flags |= LONG,
			b'L' | b'q' => d.info.flags |= LONG_DOUBLE,
			_ => break,
		}
		i += 1;
	}
	d.info.spec = get(i) as i32;
	d.end = i + 1;
	(get(i) != 0).then_some(d)
}

/// Does the format use a registered conversion?
fn wants_us(f: &[u8]) -> bool {
	let mut i = 0;
	while i < f.len() {
		if f[i] != b'%' {
			i += 1;
			continue;
		}
		match directive(f, i) {
			Some(d) if d.info.spec as u8 != b'%' && lookup(d.info.spec as u8).is_some() => return true,
			Some(d) => i = d.end,
			None => return false,
		}
	}
	false
}

/// Takes one `long double`, which Rust cannot name, as its bytes.
unsafe fn long_double(ap: &mut VaList) -> [u64; 2] {
	// SAFETY: the layout is the one in each architecture's calling convention,
	// and the size is checked.
	unsafe {
		#[cfg(target_arch = "aarch64")]
		{
			#[repr(C)]
			struct Raw {
				stack: usize,
				gr_top: usize,
				vr_top: usize,
				gr_offs: c_int,
				vr_offs: c_int,
			}
			const _: () = assert!(size_of::<Raw>() == size_of::<VaList>());
			let r = &mut *(&raw mut *ap).cast::<Raw>();
			if r.vr_offs < 0 {
				let at = r.vr_top.wrapping_add_signed(r.vr_offs as isize);
				r.vr_offs += 16;
				*(at as *const [u64; 2])
			} else {
				let at = r.stack.next_multiple_of(16);
				r.stack = at + 16;
				*(at as *const [u64; 2])
			}
		}
		#[cfg(target_arch = "x86_64")]
		{
			#[repr(C)]
			struct Raw {
				gp: c_uint,
				fp: c_uint,
				overflow: usize,
				save: usize,
			}
			const _: () = assert!(size_of::<Raw>() == size_of::<VaList>());
			let r = &mut *(&raw mut *ap).cast::<Raw>();
			let at = r.overflow.next_multiple_of(16);
			r.overflow = at + 16;
			*(at as *const [u64; 2])
		}
	}
}

// Argument types from <printf.h>.
const PA_INT: c_int = 0;
const PA_CHAR: c_int = 1;
const PA_WCHAR: c_int = 2;
const PA_STRING: c_int = 3;
const PA_WSTRING: c_int = 4;
const PA_POINTER: c_int = 5;
const PA_FLOAT: c_int = 6;
const PA_DOUBLE: c_int = 7;
const PA_FLAG_LONG_LONG: c_int = 1 << 8;
const PA_FLAG_LONG: c_int = 1 << 9;
const PA_FLAG_SHORT: c_int = 1 << 10;
const PA_FLAG_PTR: c_int = 1 << 11;

/// Formats to a stream. Returns the length or -1.
unsafe fn format(out: *mut File, f: &[u8], ap: &mut VaList) -> c_int {
	const EINVAL: c_int = 22;
	let mut total: usize = 0;
	let mut i = 0;
	// SAFETY: the program's arguments match its format; that is its duty.
	unsafe {
		while i < f.len() {
			if f[i] != b'%' {
				let n = f[i..].iter().position(|&c| c == b'%').unwrap_or(f.len() - i);
				if musl::fwrite(f[i..].as_ptr().cast(), 1, n, out) != n {
					return -1;
				}
				total += n;
				i += n;
				continue;
			}
			let Some(mut d) = directive(f, i).filter(|d| !d.positional) else { return util::fail(EINVAL) };
			if d.star.0 {
				d.info.width = ap.next_arg::<c_int>();
				if d.info.width < 0 {
					d.info.flags |= LEFT;
					d.info.width = d.info.width.wrapping_neg();
				}
			}
			if d.star.1 {
				d.info.prec = ap.next_arg::<c_int>().max(-1);
			}
			let spec = d.info.spec as u8;
			let n = match lookup(spec) {
				Some((print, args)) => custom(out, &d.info, print, args, ap),
				None => standard(out, f, i, &d, total, ap),
			};
			if n < 0 {
				return -1;
			}
			total += n as usize;
			i = d.end;
		}
	}
	c_int::try_from(total).unwrap_or(-1)
}

unsafe fn custom(out: *mut File, info: &Info, print: Print, args: Args, ap: &mut VaList) -> c_int {
	const EINVAL: c_int = 22;
	const MAX: usize = 8;
	let mut types = [PA_INT; MAX];
	let mut sizes = [0; MAX];
	let mut values = [[0u64; 2]; MAX];
	let mut at = [core::ptr::null::<c_void>(); MAX];
	// SAFETY: the program's functions get the arrays that <printf.h> describes.
	unsafe {
		let n = match args {
			Args::Sized(f) => f(info, MAX, types.as_mut_ptr(), sizes.as_mut_ptr()),
			Args::Plain(f) => f(info, MAX, types.as_mut_ptr()),
		};
		if n > MAX as c_int {
			return util::fail(EINVAL);
		}
		for k in 0..n.max(0) as usize {
			let t = types[k];
			let v = &mut values[k];
			let long = t & (PA_FLAG_LONG | PA_FLAG_LONG_LONG) != 0;
			match t & 0xff {
				_ if t & PA_FLAG_PTR != 0 => v[0] = ap.next_arg::<usize>() as u64,
				PA_INT | PA_CHAR | PA_WCHAR if !long => (&raw mut *v).cast::<c_int>().write(ap.next_arg::<c_int>()),
				PA_INT => v[0] = ap.next_arg::<u64>(),
				PA_STRING | PA_WSTRING | PA_POINTER => v[0] = ap.next_arg::<usize>() as u64,
				PA_FLOAT => (&raw mut *v).cast::<f32>().write(ap.next_arg::<f64>() as f32),
				PA_DOUBLE if !long => v[0] = ap.next_arg::<f64>().to_bits(),
				PA_DOUBLE => *v = long_double(ap),
				// The types of register_printf_type.
				_ => return util::fail(EINVAL),
			}
			at[k] = (&raw const *v).cast();
		}
		print(out, info, at.as_ptr())
	}
}

/// Lets musl print one conversion.
unsafe fn standard(out: *mut File, f: &[u8], at: usize, d: &Directive, total: usize, ap: &mut VaList) -> c_int {
	let i = &d.info;
	let spec = i.spec as u8;
	// Rebuild it with the numbers filled in for any `*`.
	let mut s: Vec<u8> = Vec::with_capacity(48);
	s.push(b'%');
	for (bit, c) in [(LEFT, b'-'), (SHOWSIGN, b'+'), (SPACE, b' '), (ALT, b'#')] {
		if i.flags & bit != 0 {
			s.push(c);
		}
	}
	if i.pad == b'0' as i32 {
		s.push(b'0');
	}
	let number = |s: &mut Vec<u8>, v: c_int| {
		let mut t = [0u8; 12];
		// SAFETY: the buffer is passed with its size.
		let n = unsafe {
			(next!(snprintf: unsafe extern "C" fn(*mut c_char, usize, *const c_char, ...) -> c_int))(
				t.as_mut_ptr().cast(),
				t.len(),
				c"%d".as_ptr(),
				v,
			)
		};
		s.extend_from_slice(&t[..n as usize]);
	};
	if i.width > 0 {
		number(&mut s, i.width);
	}
	if i.prec >= 0 {
		s.push(b'.');
		number(&mut s, i.prec);
	}
	let mods = f[at..d.end - 1].iter().rev().take_while(|c| c.is_ascii_alphabetic()).count();
	s.extend_from_slice(&f[d.end - 1 - mods..d.end]);
	s.push(0);
	let p = s.as_ptr().cast();
	let wide = i.flags & (LONG | LONG_DOUBLE) != 0;
	let fprintf = next!(fprintf: unsafe extern "C" fn(*mut File, *const c_char, ...) -> c_int);
	// SAFETY: the argument type follows from the conversion.
	unsafe {
		match spec {
			b'%' | b'm' => fprintf(out, p),
			b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'c' | b'b' | b'B' if !wide => fprintf(out, p, ap.next_arg::<c_int>()),
			b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'b' | b'B' => fprintf(out, p, ap.next_arg::<c_long>()),
			b'c' | b'C' => fprintf(out, p, ap.next_arg::<c_uint>()),
			b's' | b'S' | b'p' => fprintf(out, p, ap.next_arg::<*const c_void>()),
			b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' if i.flags & LONG_DOUBLE != 0 => {
				let r = next!(vfprintf: VFprintf)(out, p, ap.clone());
				long_double(ap);
				r
			}
			b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => fprintf(out, p, ap.next_arg::<f64>()),
			b'n' => {
				let to = ap.next_arg::<*mut c_void>();
				if wide {
					*to.cast::<c_long>() = total as c_long;
				} else if i.flags & CHAR != 0 {
					*to.cast::<i8>() = total as i8;
				} else if i.flags & SHORT != 0 {
					*to.cast::<i16>() = total as i16;
				} else {
					*to.cast::<c_int>() = total as c_int;
				}
				0
			}
			_ => util::fail(22),
		}
	}
}

type VFprintf = unsafe extern "C" fn(*mut File, *const c_char, VaList) -> c_int;

/// The format as bytes when we have to handle it ourselves.
#[inline]
unsafe fn ours<'a>(f: *const c_char) -> Option<&'a [u8]> {
	if !ANY.load(Acquire) {
		return None;
	}
	// SAFETY: `f` is a C string.
	Some(unsafe { util::bytes(f) }).filter(|f| wants_us(f))
}

/// Formats into fresh memory; the caller frees it.
unsafe fn to_memory(f: &[u8], ap: &mut VaList) -> Option<(*mut c_char, c_int)> {
	let mut text = core::ptr::null_mut();
	let mut len = 0;
	// SAFETY: the stream writes both variables when it is closed.
	unsafe {
		let m = musl::open_memstream(&mut text, &mut len);
		if m.is_null() {
			return None;
		}
		let n = format(m, f, ap);
		if musl::fclose(m) != 0 || n < 0 {
			musl::free(text.cast());
			return None;
		}
		Some((text, n))
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vfprintf(out: *mut File, f: *const c_char, mut ap: VaList) -> c_int {
	// SAFETY: passed on to the caller, here and in all functions below.
	unsafe {
		match ours(f) {
			None => next!(vfprintf: VFprintf)(out, f, ap),
			Some(f) => format(out, f, &mut ap),
		}
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vsnprintf(d: *mut c_char, n: usize, f: *const c_char, mut ap: VaList) -> c_int {
	// SAFETY: at most `n` bytes are written.
	unsafe {
		let Some(f) = ours(f) else {
			return next!(vsnprintf: unsafe extern "C" fn(*mut c_char, usize, *const c_char, VaList) -> c_int)(d, n, f, ap);
		};
		let Some((text, len)) = to_memory(f, &mut ap) else { return -1 };
		if n > 0 {
			let k = (len as usize).min(n - 1);
			core::ptr::copy_nonoverlapping(text, d, k);
			*d.add(k) = 0;
		}
		musl::free(text.cast());
		len
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vsprintf(d: *mut c_char, f: *const c_char, ap: VaList) -> c_int {
	// SAFETY: the caller vouches for the room.
	unsafe { vsnprintf(d, c_int::MAX as usize, f, ap) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vasprintf(p: *mut *mut c_char, f: *const c_char, mut ap: VaList) -> c_int {
	// SAFETY: `p` is writable.
	unsafe {
		let Some(f) = ours(f) else {
			return next!(vasprintf: unsafe extern "C" fn(*mut *mut c_char, *const c_char, VaList) -> c_int)(p, f, ap);
		};
		match to_memory(f, &mut ap) {
			Some((text, n)) => {
				*p = text;
				n
			}
			None => -1,
		}
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vdprintf(fd: c_int, f: *const c_char, mut ap: VaList) -> c_int {
	// SAFETY: plain writes of our own text.
	unsafe {
		let Some(f) = ours(f) else {
			return next!(vdprintf: unsafe extern "C" fn(c_int, *const c_char, VaList) -> c_int)(fd, f, ap);
		};
		let Some((text, n)) = to_memory(f, &mut ap) else { return -1 };
		let mut done = 0;
		while done < n as usize {
			let r = musl::write(fd, text.add(done).cast(), n as usize - done);
			if r < 0 {
				musl::free(text.cast());
				return -1;
			}
			done += r as usize;
		}
		musl::free(text.cast());
		n
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vprintf(f: *const c_char, ap: VaList) -> c_int {
	// SAFETY: as above.
	unsafe { vfprintf(musl::stdout, f, ap) }
}

macro_rules! variadic {
	($($name:ident($($a:ident: $t:ty),*) = $v:ident($($x:expr),*);)*) => {$(
		#[unsafe(no_mangle)]
		pub unsafe extern "C" fn $name($($a: $t),*, ap: ...) -> c_int {
			// SAFETY: passed on to the caller.
			unsafe { $v($($x),*, ap) }
		}
	)*};
}

variadic! {
	printf(f: *const c_char) = vfprintf(musl::stdout, f);
	fprintf(o: *mut File, f: *const c_char) = vfprintf(o, f);
	sprintf(d: *mut c_char, f: *const c_char) = vsprintf(d, f);
	snprintf(d: *mut c_char, n: usize, f: *const c_char) = vsnprintf(d, n, f);
	asprintf(p: *mut *mut c_char, f: *const c_char) = vasprintf(p, f);
	dprintf(fd: c_int, f: *const c_char) = vdprintf(fd, f);
}

/// The argument types that a format takes; returns how many there are.
#[unsafe(no_mangle)]
unsafe extern "C" fn parse_printf_format(f: *const c_char, n: usize, types: *mut c_int) -> usize {
	// SAFETY: `f` is a C string and `types` has room for `n` entries.
	unsafe {
		let f = util::bytes(f);
		let mut count = 0;
		let mut add = |t: c_int| {
			if count < n {
				*types.add(count) = t;
			}
			count += 1;
		};
		let mut i = 0;
		while i < f.len() {
			if f[i] != b'%' {
				i += 1;
				continue;
			}
			let Some(d) = directive(f, i) else { break };
			i = d.end;
			if d.star.0 {
				add(PA_INT);
			}
			if d.star.1 {
				add(PA_INT);
			}
			let g = d.info.flags;
			let size = if g & LONG_DOUBLE != 0 {
				PA_FLAG_LONG_LONG
			} else if g & LONG != 0 {
				PA_FLAG_LONG
			} else if g & SHORT != 0 {
				PA_FLAG_SHORT
			} else if g & CHAR != 0 {
				PA_CHAR
			} else {
				0
			};
			match d.info.spec as u8 {
				b'%' | b'm' => {}
				b'd' | b'i' | b'o' | b'u' | b'x' | b'X' => add(PA_INT | size),
				b'c' if g & LONG != 0 => add(PA_WCHAR),
				b'c' => add(PA_CHAR),
				b'C' => add(PA_WCHAR),
				b's' if g & LONG != 0 => add(PA_WSTRING),
				b's' => add(PA_STRING),
				b'S' => add(PA_WSTRING),
				b'p' => add(PA_POINTER),
				b'n' => add(PA_INT | PA_FLAG_PTR | size),
				b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => add(PA_DOUBLE | size & PA_FLAG_LONG_LONG),
				c => {
					let mut t = [PA_INT; 8];
					let mut s = [0; 8];
					let k = match lookup(c) {
						Some((_, Args::Sized(a))) => a(&d.info, 8, t.as_mut_ptr(), s.as_mut_ptr()),
						Some((_, Args::Plain(a))) => a(&d.info, 8, t.as_mut_ptr()),
						None => 0,
					};
					for &t in &t[..k.clamp(0, 8) as usize] {
						add(t);
					}
				}
			}
		}
		count
	}
}

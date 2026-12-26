//! The checked functions that `_FORTIFY_SOURCE` programs call.
//!
//! Each takes the size of the destination object as the compiler knows it and
//! ends the process when the operation would write or read past it.

use crate::{musl, util};
use core::ffi::{VaList, c_char, c_int, c_long, c_uint, c_void};

type Wchar = i32;
type File = c_void;

const WCHAR: usize = size_of::<Wchar>();

#[unsafe(no_mangle)]
unsafe extern "C" fn __chk_fail() -> ! {
	util::fatal(format_args!("*** buffer overflow detected ***: terminated"))
}

#[inline]
fn need(ok: bool) {
	if !ok {
		// SAFETY: takes no arguments.
		unsafe { __chk_fail() }
	}
}

/// `checked!(name(args) -> ret, condition, call)`: check, then run the function.
macro_rules! checked {
	($($name:ident($($a:ident: $t:ty),*) $(-> $r:ty)?, $cond:expr, $call:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t),*) $(-> $r)? {
			// SAFETY: the arguments satisfy the unchecked function's contract,
			// which is the caller's duty, and the size check has passed.
			#[allow(unused_unsafe)]
			unsafe {
				need($cond);
				$call
			}
		}
	)*};
}

checked! {
	__memcpy_chk(d: *mut c_void, s: *const c_void, n: usize, size: usize) -> *mut c_void, n <= size, musl::memcpy(d, s, n);
	__memmove_chk(d: *mut c_void, s: *const c_void, n: usize, size: usize) -> *mut c_void, n <= size, musl::memmove(d, s, n);
	__mempcpy_chk(d: *mut c_void, s: *const c_void, n: usize, size: usize) -> *mut c_void, n <= size, musl::mempcpy(d, s, n);
	__memset_chk(d: *mut c_void, c: c_int, n: usize, size: usize) -> *mut c_void, n <= size, musl::memset(d, c, n);
	__memset_explicit_chk(d: *mut c_void, c: c_int, n: usize, size: usize) -> *mut c_void, n <= size, musl::memset(d, c, n);
	// 10 is AF_INET6.
	__inet_pton_chk(family: c_int, s: *const c_char, d: *mut c_void, size: usize) -> c_int,
		size >= if family == 10 { 16 } else { 4 }, musl::inet_pton(family, s, d);
	__inet_ntop_chk(family: c_int, a: *const c_void, d: *mut c_char, n: c_uint, size: usize) -> *const c_char,
		n as usize <= size, musl::inet_ntop(family, a, d, n);
	__explicit_bzero_chk(d: *mut c_void, n: usize, size: usize), n <= size, musl::explicit_bzero(d, n);
	__strcpy_chk(d: *mut c_char, s: *const c_char, size: usize) -> *mut c_char, musl::strlen(s) < size, musl::strcpy(d, s);
	__stpcpy_chk(d: *mut c_char, s: *const c_char, size: usize) -> *mut c_char, musl::strlen(s) < size, musl::stpcpy(d, s);
	__strncpy_chk(d: *mut c_char, s: *const c_char, n: usize, size: usize) -> *mut c_char, n <= size, musl::strncpy(d, s, n);
	__stpncpy_chk(d: *mut c_char, s: *const c_char, n: usize, size: usize) -> *mut c_char, n <= size, musl::stpncpy(d, s, n);
	__strcat_chk(d: *mut c_char, s: *const c_char, size: usize) -> *mut c_char,
		musl::strlen(s) < size.saturating_sub(musl::strnlen(d, size)), musl::strcat(d, s);
	__strncat_chk(d: *mut c_char, s: *const c_char, n: usize, size: usize) -> *mut c_char,
		musl::strnlen(s, n) < size.saturating_sub(musl::strnlen(d, size)), musl::strncat(d, s, n);
	__strlcpy_chk(d: *mut c_char, s: *const c_char, n: usize, size: usize) -> usize, n <= size, musl::strlcpy(d, s, n);
	__strlcat_chk(d: *mut c_char, s: *const c_char, n: usize, size: usize) -> usize, n <= size, musl::strlcat(d, s, n);

	__read_chk(fd: c_int, b: *mut c_void, n: usize, size: usize) -> isize, n <= size, musl::read(fd, b, n);
	__pread_chk(fd: c_int, b: *mut c_void, n: usize, at: i64, size: usize) -> isize, n <= size, musl::pread(fd, b, n, at);
	__pread64_chk(fd: c_int, b: *mut c_void, n: usize, at: i64, size: usize) -> isize, n <= size, musl::pread(fd, b, n, at);
	__readlink_chk(p: *const c_char, b: *mut c_char, n: usize, size: usize) -> isize, n <= size, musl::readlink(p, b, n);
	__readlinkat_chk(fd: c_int, p: *const c_char, b: *mut c_char, n: usize, size: usize) -> isize, n <= size, musl::readlinkat(fd, p, b, n);
	__recv_chk(fd: c_int, b: *mut c_void, n: usize, size: usize, f: c_int) -> isize, n <= size, musl::recv(fd, b, n, f);
	__recvfrom_chk(fd: c_int, b: *mut c_void, n: usize, size: usize, f: c_int, a: *mut c_void, l: *mut u32) -> isize,
		n <= size, musl::recvfrom(fd, b, n, f, a, l);
	__poll_chk(p: *mut c_void, n: usize, t: c_int, size: usize) -> c_int, size / 8 >= n, musl::poll(p, n, t);
	__ppoll_chk(p: *mut c_void, n: usize, t: *const c_void, m: *const c_void, size: usize) -> c_int, size / 8 >= n, musl::ppoll(p, n, t, m);
	__getcwd_chk(b: *mut c_char, n: usize, size: usize) -> *mut c_char, n <= size, musl::getcwd(b, n);
	__getwd_chk(b: *mut c_char, size: usize) -> *mut c_char, true, getwd(b, size);
	__realpath_chk(p: *const c_char, b: *mut c_char, size: usize) -> *mut c_char, size >= 4096, musl::realpath(p, b);
	__confstr_chk(name: c_int, b: *mut c_char, n: usize, size: usize) -> usize, n <= size, musl::confstr(name, b, n);
	__getgroups_chk(n: c_int, g: *mut u32, size: usize) -> c_int, n < 0 || n as usize * 4 <= size, musl::getgroups(n, g);
	__gethostname_chk(b: *mut c_char, n: usize, size: usize) -> c_int, n <= size, musl::gethostname(b, n);
	__getdomainname_chk(b: *mut c_char, n: usize, size: usize) -> c_int, n <= size, musl::getdomainname(b, n);
	__getlogin_r_chk(b: *mut c_char, n: usize, size: usize) -> c_int, n <= size, musl::getlogin_r(b, n);
	__ttyname_r_chk(fd: c_int, b: *mut c_char, n: usize, size: usize) -> c_int, n <= size, musl::ttyname_r(fd, b, n);
	__ptsname_r_chk(fd: c_int, b: *mut c_char, n: usize, size: usize) -> c_int, n <= size, musl::ptsname_r(fd, b, n);

	__fgets_chk(b: *mut c_char, size: usize, n: c_int, f: *mut File) -> *mut c_char, n <= 0 || n as usize <= size, musl::fgets(b, n, f);
	__fgets_unlocked_chk(b: *mut c_char, size: usize, n: c_int, f: *mut File) -> *mut c_char,
		n <= 0 || n as usize <= size, musl::fgets_unlocked(b, n, f);
	__fread_chk(b: *mut c_void, size: usize, each: usize, n: usize, f: *mut File) -> usize,
		each.checked_mul(n).is_some_and(|t| t <= size), musl::fread(b, each, n, f);
	__fread_unlocked_chk(b: *mut c_void, size: usize, each: usize, n: usize, f: *mut File) -> usize,
		each.checked_mul(n).is_some_and(|t| t <= size), musl::fread_unlocked(b, each, n, f);
	__gets_chk(b: *mut c_char, size: usize) -> *mut c_char, size > 0, gets(b, size);
	__fgetws_chk(b: *mut Wchar, size: usize, n: c_int, f: *mut File) -> *mut Wchar, n <= 0 || n as usize <= size, musl::fgetws(b, n, f);
	__fgetws_unlocked_chk(b: *mut Wchar, size: usize, n: c_int, f: *mut File) -> *mut Wchar,
		n <= 0 || n as usize <= size, musl::fgetws_unlocked(b, n, f);

	// Sizes of wide buffers count characters, except where noted.
	__wmemcpy_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wmemcpy(d, s, n);
	__wmemmove_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wmemmove(d, s, n);
	__wmempcpy_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wmemcpy(d, s, n).add(n);
	__wmemset_chk(d: *mut Wchar, c: Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wmemset(d, c, n);
	__wcscpy_chk(d: *mut Wchar, s: *const Wchar, size: usize) -> *mut Wchar, musl::wcslen(s) < size, musl::wcscpy(d, s);
	__wcpcpy_chk(d: *mut Wchar, s: *const Wchar, size: usize) -> *mut Wchar, musl::wcslen(s) < size, musl::wcpcpy(d, s);
	__wcsncpy_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wcsncpy(d, s, n);
	__wcpncpy_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar, n <= size, musl::wcpncpy(d, s, n);
	__wcscat_chk(d: *mut Wchar, s: *const Wchar, size: usize) -> *mut Wchar,
		musl::wcslen(s) < size.saturating_sub(musl::wcsnlen(d, size)), musl::wcscat(d, s);
	__wcsncat_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> *mut Wchar,
		musl::wcsnlen(s, n) < size.saturating_sub(musl::wcsnlen(d, size)), musl::wcsncat(d, s, n);
	__wcrtomb_chk(d: *mut c_char, c: Wchar, st: *mut c_void, size: usize) -> usize, size >= musl::__ctype_get_mb_cur_max(), musl::wcrtomb(d, c, st);
	__wctomb_chk(d: *mut c_char, c: Wchar, size: usize) -> c_int, size >= musl::__ctype_get_mb_cur_max(), musl::wctomb(d, c);
	__mbstowcs_chk(d: *mut Wchar, s: *const c_char, n: usize, size: usize) -> usize, n <= size, musl::mbstowcs(d, s, n);
	__mbsrtowcs_chk(d: *mut Wchar, s: *mut *const c_char, n: usize, st: *mut c_void, size: usize) -> usize, n <= size, musl::mbsrtowcs(d, s, n, st);
	__mbsnrtowcs_chk(d: *mut Wchar, s: *mut *const c_char, m: usize, n: usize, st: *mut c_void, size: usize) -> usize,
		n <= size, musl::mbsnrtowcs(d, s, m, n, st);
	__wcstombs_chk(d: *mut c_char, s: *const Wchar, n: usize, size: usize) -> usize, n <= size, musl::wcstombs(d, s, n);
	__wcsrtombs_chk(d: *mut c_char, s: *mut *const Wchar, n: usize, st: *mut c_void, size: usize) -> usize, n <= size, musl::wcsrtombs(d, s, n, st);
	__wcsnrtombs_chk(d: *mut c_char, s: *mut *const Wchar, m: usize, n: usize, st: *mut c_void, size: usize) -> usize,
		n <= size, musl::wcsnrtombs(d, s, m, n, st);

	__fdelt_chk(fd: c_long) -> c_long, (0..1024).contains(&fd), fd / c_long::BITS as c_long;
	__fdelt_warn(fd: c_long) -> c_long, (0..1024).contains(&fd), fd / c_long::BITS as c_long;
}

unsafe fn getwd(b: *mut c_char, size: usize) -> *mut c_char {
	const ERANGE: c_int = 34;
	// SAFETY: getcwd writes at most `size` bytes. getwd has no way to report a
	// short buffer, so a path that does not fit counts as an overflow.
	unsafe {
		let r = musl::getcwd(b, size.min(4096));
		need(!r.is_null() || size >= 4096 || util::errno() != ERANGE);
		r
	}
}

unsafe fn gets(b: *mut c_char, size: usize) -> *mut c_char {
	const EOF: c_int = -1;
	let mut n = 0;
	loop {
		// SAFETY: reads standard input; every write is checked against `size`.
		unsafe {
			let c = musl::getchar();
			if c == EOF && (n == 0 || musl::ferror(musl::stdin) != 0) {
				return core::ptr::null_mut();
			}
			need(n < size);
			if c == EOF || c == b'\n' as c_int {
				*b.add(n) = 0;
				return b;
			}
			*b.add(n) = c as c_char;
			n += 1;
		}
	}
}

/// glibc stops a jump to a frame that has already returned. We cannot tell a
/// dead frame from a signal stack here, so the jump goes ahead unchecked.
#[unsafe(no_mangle)]
unsafe extern "C" fn __longjmp_chk(env: *mut c_void, v: c_int) -> ! {
	// SAFETY: passed on to the caller.
	unsafe { musl::longjmp(env, v) }
}

// The printf family. `flag` asks glibc to reject %n in writable memory; that
// extra check is not made.

/// Runs `vsnprintf` for the functions that must not cut off their output.
unsafe fn sprintf(d: *mut c_char, size: usize, f: *const c_char, ap: VaList) -> c_int {
	need(size > 0);
	// SAFETY: writes at most `size` bytes.
	unsafe {
		let n = crate::printf::vsnprintf(d, size.min(c_int::MAX as usize), f, ap);
		need(n < 0 || (n as usize) < size);
		n
	}
}

macro_rules! printf_like {
	($($name:ident / $v:ident($($a:ident: $t:ty),*), |$ap:ident| $cond:expr, $call:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t),*, $ap: ...) -> c_int {
			// SAFETY: the format and its arguments are the caller's duty.
			unsafe {
				need($cond);
				$call
			}
		}
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $v($($a: $t),*, $ap: VaList) -> c_int {
			// SAFETY: as above.
			unsafe {
				need($cond);
				$call
			}
		}
	)*};
}

printf_like! {
	__printf_chk / __vprintf_chk(_flag: c_int, f: *const c_char), |ap| true, crate::printf::vfprintf(musl::stdout, f, ap);
	__fprintf_chk / __vfprintf_chk(o: *mut File, _flag: c_int, f: *const c_char), |ap| true, crate::printf::vfprintf(o, f, ap);
	__dprintf_chk / __vdprintf_chk(fd: c_int, _flag: c_int, f: *const c_char), |ap| true, crate::printf::vdprintf(fd, f, ap);
	__asprintf_chk / __vasprintf_chk(p: *mut *mut c_char, _flag: c_int, f: *const c_char), |ap| true, crate::printf::vasprintf(p, f, ap);
	__sprintf_chk / __vsprintf_chk(d: *mut c_char, _flag: c_int, size: usize, f: *const c_char), |ap| true, sprintf(d, size, f, ap);
	__snprintf_chk / __vsnprintf_chk(d: *mut c_char, n: usize, _flag: c_int, size: usize, f: *const c_char),
		|ap| n <= size, crate::printf::vsnprintf(d, n, f, ap);
	__wprintf_chk / __vwprintf_chk(_flag: c_int, f: *const Wchar), |ap| true, musl::vfwprintf(musl::stdout, f, ap);
	__fwprintf_chk / __vfwprintf_chk(o: *mut File, _flag: c_int, f: *const Wchar), |ap| true, musl::vfwprintf(o, f, ap);
	__swprintf_chk / __vswprintf_chk(d: *mut Wchar, n: usize, _flag: c_int, size: usize, f: *const Wchar),
		|ap| n <= size, musl::vswprintf(d, n, f, ap);
	__obstack_printf_chk / __obstack_vprintf_chk(o: *mut crate::obstack::Obstack, _flag: c_int, f: *const c_char),
		|ap| true, crate::obstack::vprintf(o, f, ap);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __syslog_chk(pri: c_int, _flag: c_int, f: *const c_char, ap: ...) {
	// SAFETY: the format and its arguments are the caller's duty.
	unsafe { musl::vsyslog(pri, f, ap) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __vsyslog_chk(pri: c_int, _flag: c_int, f: *const c_char, ap: VaList) {
	// SAFETY: as above.
	unsafe { musl::vsyslog(pri, f, ap) }
}

// __wcslcpy_chk and __wcslcat_chk check first and then share the plain versions.
checked! {
	__wcslcpy_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> usize, n <= size, crate::misc::wcslcpy(d, s, n);
	__wcslcat_chk(d: *mut Wchar, s: *const Wchar, n: usize, size: usize) -> usize, n <= size, crate::misc::wcslcat(d, s, n);
}

const _: () = assert!(WCHAR == 4);

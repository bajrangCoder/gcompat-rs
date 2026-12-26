//! Small functions that need no module of their own.

use crate::caller::{is_glibc, with_caller};
use crate::next::next;
use crate::util::{self, bytes};
use crate::{abi, musl};
use core::ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use core::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

// ---- Version ----------------------------------------------------------------

/// The glibc version whose symbols this library aims to provide.
const VERSION: &CStr = c"2.41";

#[unsafe(no_mangle)]
extern "C" fn gnu_get_libc_version() -> *const c_char {
	VERSION.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn gnu_get_libc_release() -> *const c_char {
	c"stable".as_ptr()
}

/// Zero means "there may be other threads", which is always a safe answer. It
/// only costs libstdc++ a few atomic instructions.
#[unsafe(no_mangle)]
static __libc_single_threaded: AtomicU8 = AtomicU8::new(0);

// ---- Errors -----------------------------------------------------------------

#[unsafe(no_mangle)]
static error_message_count: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static error_one_per_line: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static mut error_print_progname: Option<unsafe extern "C" fn()> = None;

unsafe fn report(status: c_int, errnum: c_int, at: Option<(*const c_char, c_uint)>, f: *const c_char, ap: core::ffi::VaList) {
	static LAST: util::Lock = util::Lock::new();
	static mut SEEN: (*const c_char, c_uint) = (core::ptr::null(), 0);
	// SAFETY: strings and arguments are the caller's duty; SEEN is only touched
	// under the lock.
	unsafe {
		musl::fflush(musl::stdout);
		if let Some(at) = at
			&& error_one_per_line.load(Relaxed) != 0
		{
			let _g = LAST.lock();
			let same = SEEN.1 == at.1 && (SEEN.0 == at.0 || (!SEEN.0.is_null() && !at.0.is_null() && bytes(SEEN.0) == bytes(at.0)));
			if same {
				return;
			}
			SEEN = at;
		}
		let err = musl::stderr;
		match error_print_progname {
			Some(p) => p(),
			None => {
				crate::printf::fprintf(err, c"%s:".as_ptr(), musl::program_invocation_name);
				if at.is_none() {
					musl::fputs(c" ".as_ptr(), err);
				}
			}
		}
		if let Some((file, line)) = at {
			if file.is_null() {
				musl::fputs(c" ".as_ptr(), err);
			} else {
				crate::printf::fprintf(err, c"%s:%u: ".as_ptr(), file, line);
			}
		}
		crate::printf::vfprintf(err, f, ap);
		error_message_count.fetch_add(1, Relaxed);
		if errnum != 0 {
			crate::printf::fprintf(err, c": %s".as_ptr(), musl::strerror(errnum));
		}
		musl::fputs(c"\n".as_ptr(), err);
		musl::fflush(err);
		if status != 0 {
			crate::start::exit(status);
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn error(status: c_int, errnum: c_int, f: *const c_char, ap: ...) {
	// SAFETY: passed on to the caller.
	unsafe { report(status, errnum, None, f, ap) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn error_at_line(status: c_int, errnum: c_int, file: *const c_char, line: c_uint, f: *const c_char, ap: ...) {
	// SAFETY: as above.
	unsafe { report(status, errnum, Some((file, line)), f, ap) }
}

/// Two functions share this name. Programs built with _GNU_SOURCE get one that
/// returns the message and may ignore the buffer; POSIX's returns an error
/// number. musl has only the second.
unsafe extern "C" fn strerror_r_for(e: c_int, buf: *mut c_char, n: usize, caller: usize) -> *const c_char {
	// SAFETY: `buf` has room for `n` bytes.
	unsafe {
		if !is_glibc(caller) {
			return musl::__xpg_strerror_r(e, buf, n) as isize as *const c_char;
		}
		let known = musl::strerror(e);
		let unknown = bytes(known) == b"No error information" && e != 0;
		if e == 0 {
			return c"Success".as_ptr();
		}
		if !unknown {
			return known;
		}
		if n > 0 {
			crate::printf::snprintf(buf, n, c"Unknown error %d".as_ptr(), e);
		}
		buf
	}
}
with_caller!(strerror_r, 3, crate::misc::strerror_r_for);

// ---- Strings ----------------------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn rawmemchr(s: *const c_void, c: c_int) -> *mut c_void {
	// SAFETY: the caller promises that the byte occurs.
	unsafe {
		let mut p = s.cast::<u8>();
		while *p != c as u8 {
			p = p.add(1);
		}
		p as *mut c_void
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn wmempcpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
	// SAFETY: `d` has room for `n` characters.
	unsafe { musl::wmemcpy(d, s, n).add(n) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcslcpy(d: *mut i32, s: *const i32, n: usize) -> usize {
	// SAFETY: `s` is terminated and `d` has room for `n` characters.
	unsafe {
		let len = musl::wcslen(s);
		if n > 0 {
			let k = len.min(n - 1);
			musl::wmemcpy(d, s, k);
			*d.add(k) = 0;
		}
		len
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn wcslcat(d: *mut i32, s: *const i32, n: usize) -> usize {
	// SAFETY: as above; an unterminated `d` counts as `n` long.
	unsafe {
		let have = musl::wcsnlen(d, n);
		have + wcslcpy(d.add(have), s, n - have)
	}
}

/// Flips bits so that a string is not readable at a glance.
#[unsafe(no_mangle)]
unsafe extern "C" fn memfrob(s: *mut c_void, n: usize) -> *mut c_void {
	for i in 0..n {
		// SAFETY: `s` has `n` bytes.
		unsafe { *s.cast::<u8>().add(i) ^= 42 }
	}
	s
}

/// Shuffles a string.
#[unsafe(no_mangle)]
unsafe extern "C" fn strfry(s: *mut c_char) -> *mut c_char {
	// SAFETY: `s` is a writable C string; indices stay below its length.
	unsafe {
		let n = bytes(s).len();
		for i in (1..n).rev() {
			let j = crate::random::arc4random_uniform(i as u32 + 1) as usize;
			core::ptr::swap(s.add(i), s.add(j));
		}
	}
	s
}

/// Like `strcspn` for a set of two bytes; old headers inlined calls to it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __strcspn_c2(s: *const c_char, a: c_int, b: c_int) -> usize {
	// SAFETY: `s` is a C string.
	let s = unsafe { bytes(s) };
	s.iter().position(|&c| c == a as u8 || c == b as u8).unwrap_or(s.len())
}

/// `strsep` as old headers called it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __strsep_g(s: *mut *mut c_char, d: *const c_char) -> *mut c_char {
	// SAFETY: passed on to the caller.
	unsafe { musl::strsep(s, d) }
}

/// Both strings match exactly: used for `switch`-like comparisons.
#[unsafe(no_mangle)]
unsafe extern "C" fn __memcmpeq(a: *const c_void, b: *const c_void, n: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { musl::memcmp(a, b, n) }
}

/// Is the answer yes or no, by the locale's patterns?
#[unsafe(no_mangle)]
unsafe extern "C" fn rpmatch(s: *const c_char) -> c_int {
	// musl's only patterns are ^[yY] and ^[nN].
	// SAFETY: `s` is a C string.
	match unsafe { bytes(s) }.first() {
		Some(b'y' | b'Y') => 1,
		Some(b'n' | b'N') => 0,
		_ => -1,
	}
}

// ---- Files and paths --------------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn canonicalize_file_name(p: *const c_char) -> *mut c_char {
	// SAFETY: a null buffer makes realpath allocate one.
	unsafe { musl::realpath(p, core::ptr::null_mut()) }
}

/// Fortified `open` without a mode: creating a file needs one.
unsafe fn open_2(dir: c_int, p: *const c_char, flags: c_int) -> c_int {
	const O_CREAT: c_int = 0o100;
	#[cfg(target_arch = "aarch64")]
	const O_TMPFILE: c_int = 0o20040000;
	#[cfg(target_arch = "x86_64")]
	const O_TMPFILE: c_int = 0o20200000;
	if flags & O_CREAT != 0 || flags & O_TMPFILE == O_TMPFILE {
		util::fatal(format_args!("*** invalid open call: O_CREAT or O_TMPFILE without mode ***: terminated"));
	}
	// SAFETY: `p` is a C string.
	unsafe { musl::openat(dir, p, flags) }
}

const AT_FDCWD: c_int = -100;

#[unsafe(no_mangle)]
unsafe extern "C" fn __open_2(p: *const c_char, flags: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { open_2(AT_FDCWD, p, flags) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __openat_2(dir: c_int, p: *const c_char, flags: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { open_2(dir, p, flags) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __mq_open_2(p: *const c_char, flags: c_int) -> c_int {
	if flags & 0o100 != 0 {
		util::fatal(format_args!("*** invalid mq_open call: O_CREAT without mode and attr ***: terminated"));
	}
	// SAFETY: passed on to the caller.
	unsafe { musl::mq_open(p, flags) }
}

use crate::spawn::{Actions, Attr};
type Spawn = unsafe extern "C" fn(*mut c_int, *const c_char, *const Actions, *const Attr, *const *mut c_char, *const *mut c_char) -> c_int;

unsafe fn pidfd_spawn_with(
	f: Spawn,
	pidfd: *mut c_int,
	path: *const c_char,
	acts: *const Actions,
	attr: *const Attr,
	argv: *const *mut c_char,
	envp: *const *mut c_char,
) -> c_int {
	let mut pid = 0;
	// SAFETY: passed on to the caller. The child cannot be reaped by others
	// before pidfd_open unless SIGCHLD is ignored; then the open fails and the
	// error is reported.
	unsafe {
		let r = f(&mut pid, path, acts, attr, argv, envp);
		if r != 0 {
			return r;
		}
		let fd = musl::syscall(abi::SYS_PIDFD_OPEN, pid, 0) as c_int;
		if fd < 0 {
			return util::errno();
		}
		*pidfd = fd;
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pidfd_spawn(
	fd: *mut c_int,
	path: *const c_char,
	acts: *const Actions,
	attr: *const Attr,
	argv: *const *mut c_char,
	envp: *const *mut c_char,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { pidfd_spawn_with(crate::spawn::posix_spawn, fd, path, acts, attr, argv, envp) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pidfd_spawnp(
	fd: *mut c_int,
	path: *const c_char,
	acts: *const Actions,
	attr: *const Attr,
	argv: *const *mut c_char,
	envp: *const *mut c_char,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { pidfd_spawn_with(crate::spawn::posix_spawnp, fd, path, acts, attr, argv, envp) }
}

// ---- Processes and system ---------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn group_member(gid: c_uint) -> c_int {
	let mut list = [0u32; 1024];
	// SAFETY: the array is passed with its size. Linux allows more groups than
	// that, so a larger set goes through the heap.
	unsafe {
		if gid == musl::getgid() || gid == musl::getegid() {
			return 1;
		}
		let n = musl::getgroups(0, core::ptr::null_mut()).max(0) as usize;
		if n <= list.len() {
			let n = musl::getgroups(n as c_int, list.as_mut_ptr()).max(0) as usize;
			return list[..n].contains(&gid) as c_int;
		}
		let mut v = alloc::vec![0u32; n];
		let n = musl::getgroups(n as c_int, v.as_mut_ptr()).max(0) as usize;
		v[..n].contains(&gid) as c_int
	}
}

#[unsafe(no_mangle)]
extern "C" fn gnu_dev_major(d: u64) -> c_uint {
	((d >> 8 & 0xfff) | (d >> 32 & !0xfff)) as c_uint
}

#[unsafe(no_mangle)]
extern "C" fn gnu_dev_minor(d: u64) -> c_uint {
	((d & 0xff) | (d >> 12 & !0xff)) as c_uint
}

#[unsafe(no_mangle)]
extern "C" fn gnu_dev_makedev(major: c_uint, minor: c_uint) -> u64 {
	let (a, b) = (major as u64, minor as u64);
	(a & 0xfff) << 8 | (a & !0xfff) << 32 | (b & 0xff) | (b & !0xff) << 12
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __sched_cpualloc(n: usize) -> *mut c_void {
	const BITS: usize = c_long::BITS as usize;
	// SAFETY: plain allocation.
	unsafe { musl::malloc(n.div_ceil(BITS) * size_of::<c_long>()) }
}

/// `exit` handlers that also see the exit status. `start::exit` records it.
#[unsafe(no_mangle)]
unsafe extern "C" fn on_exit(f: unsafe extern "C" fn(c_int, *mut c_void), arg: *mut c_void) -> c_int {
	type Handler = (unsafe extern "C" fn(c_int, *mut c_void), *mut c_void);
	unsafe extern "C" fn run(h: *mut c_void) {
		// SAFETY: `h` is the block made below; it is used once.
		unsafe {
			let (f, arg) = h.cast::<Handler>().read();
			musl::free(h);
			f(crate::start::exit_status(), arg)
		}
	}
	// SAFETY: a fresh block of the right size, initialised before use.
	unsafe {
		let h = musl::malloc(size_of::<Handler>()).cast::<Handler>();
		if h.is_null() {
			return -1;
		}
		h.write((f, arg));
		musl::__cxa_atexit(Some(run), h.cast(), core::ptr::null_mut())
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tmpnam_r(s: *mut c_char) -> *mut c_char {
	// SAFETY: `s` has L_tmpnam bytes by contract, 20 in both libraries.
	unsafe { if s.is_null() { core::ptr::null_mut() } else { musl::tmpnam(s) } }
}

/// `sigpause` with a flag that says whether the argument is a signal number.
#[unsafe(no_mangle)]
unsafe extern "C" fn __sigpause(sig_or_mask: c_int, is_sig: c_int) -> c_int {
	// SAFETY: the set is larger than the kernel's 64 signals.
	unsafe {
		if is_sig != 0 {
			return musl::sigpause(sig_or_mask);
		}
		let mut set = [0u64; 16];
		set[0] = sig_or_mask as c_uint as u64;
		musl::sigsuspend(set.as_ptr().cast())
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __assert(expr: *const c_char, file: *const c_char, line: c_int) -> ! {
	// SAFETY: passed on to the caller.
	unsafe { musl::__assert_fail(expr, file, line, core::ptr::null()) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __assert_perror_fail(errnum: c_int, file: *const c_char, line: c_uint, func: *const c_char) -> ! {
	// SAFETY: strings are the caller's duty; both may be null.
	unsafe {
		let func = if func.is_null() { c"?".as_ptr() } else { func };
		crate::printf::fprintf(
			musl::stderr,
			c"%s: %s:%u: %s: Unexpected error: %s.\n".as_ptr(),
			musl::program_invocation_short_name,
			file,
			line,
			func,
			musl::strerror(errnum),
		);
	}
	util::abort()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getwd(buf: *mut c_char) -> *mut c_char {
	const PATH_MAX: usize = 4096;
	// SAFETY: `buf` has PATH_MAX bytes by contract.
	unsafe { musl::getcwd(buf, PATH_MAX) }
}

/// Since glibc 2.34 these have no effect unless its debugging library is
/// preloaded, which is never the case here.
#[unsafe(no_mangle)]
extern "C" fn mtrace() {}

#[unsafe(no_mangle)]
extern "C" fn muntrace() {}

// ---- getopt -----------------------------------------------------------------

/// glibc's getopt moves options in front of other arguments; musl's stops at
/// the first other argument. musl's getopt_long does move them.
unsafe extern "C" fn getopt_for(argc: c_int, argv: *const *mut c_char, opts: *const c_char, caller: usize) -> c_int {
	type Getopt = unsafe extern "C" fn(c_int, *const *mut c_char, *const c_char) -> c_int;
	// SAFETY: passed on to the caller. The option list is empty.
	unsafe {
		let i = musl::optind as isize;
		let long = i > 0 && i < argc as isize && {
			let a = *argv.offset(i);
			!a.is_null() && bytes(a).starts_with(b"--")
		};
		if !is_glibc(caller) || long || !musl::getenv(c"POSIXLY_CORRECT".as_ptr()).is_null() {
			return next!(getopt: Getopt)(argc, argv, opts);
		}
		static NONE: [usize; 4] = [0; 4];
		musl::getopt_long(argc, argv, opts, NONE.as_ptr().cast(), core::ptr::null_mut())
	}
}
with_caller!(getopt, 3, crate::misc::getopt_for);

/// The size of a socket address of this family; zero when unknown.
#[unsafe(no_mangle)]
unsafe extern "C" fn __libc_sa_len(family: u16) -> c_int {
	match family {
		1 => 110,
		2 => 16,
		10 => 28,
		17 => 20,
		16 => 12,
		_ => 0,
	}
}

/// `CMSG_NXTHDR` as a function: the control message after `c`, or null.
#[unsafe(no_mangle)]
unsafe extern "C" fn __cmsg_nxthdr(m: *mut Msghdr, c: *mut usize) -> *mut usize {
	const HEADER: usize = 16;
	// SAFETY: both point into one control buffer, whose bounds `m` gives. The
	// next header is only returned when it lies inside.
	unsafe {
		let len = *c;
		if len < HEADER {
			return core::ptr::null_mut();
		}
		let end = (*m).control as usize + (*m).control_len;
		let left = end - c as usize;
		let step = len.next_multiple_of(8);
		if step < len || step + HEADER > left {
			return core::ptr::null_mut();
		}
		c.byte_add(step)
	}
}

/// `struct msghdr`
#[repr(C)]
struct Msghdr {
	name: *mut c_void,
	name_len: c_uint,
	iov: *mut c_void,
	iov_len: usize,
	control: *mut c_void,
	control_len: usize,
	flags: c_int,
}

/// The bits of `mask` that hold for `c`, from the table behind <ctype.h>.
#[unsafe(no_mangle)]
unsafe extern "C" fn __isctype(c: c_int, mask: c_int) -> c_int {
	// SAFETY: the table covers -128 to 255, the values C allows here.
	unsafe { *(*musl::__ctype_b_loc()).offset(c as isize) as c_int & mask }
}

// ---- Small functions from C23 -----------------------------------------------

#[unsafe(no_mangle)]
extern "C" fn uabs(v: c_int) -> c_uint {
	v.unsigned_abs()
}

#[unsafe(no_mangle)]
extern "C" fn ulabs(v: c_long) -> c_ulong {
	v.unsigned_abs()
}

#[unsafe(no_mangle)]
extern "C" fn ullabs(v: i64) -> u64 {
	v.unsigned_abs()
}

#[unsafe(no_mangle)]
extern "C" fn umaxabs(v: i64) -> u64 {
	v.unsigned_abs()
}

/// The largest power of two that divides the address; 0 for a null pointer.
#[unsafe(no_mangle)]
extern "C" fn memalignment(p: *const c_void) -> usize {
	let a = p as usize;
	a.isolate_lowest_one()
}

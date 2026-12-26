//! Small functions from BSD, System V and glibc's own past.

use crate::abi::{self, Timespec};
use crate::musl;
use crate::util::{self, Lock, bytes};
use core::ffi::{c_char, c_int, c_long, c_uint, c_void};

const EINVAL: c_int = 22;
const ENOSYS: c_int = 38;

/// Linux has nothing like these; glibc fails in the same way.
macro_rules! no_such_call {
	($($name:ident)*) => {$(
		#[unsafe(no_mangle)]
		extern "C" fn $name() -> c_int {
			util::fail(ENOSYS)
		}
	)*};
}
no_such_call! { chflags fchflags revoke setlogin gtty stty sigreturn }

/// Hooks that do nothing unless the program brings its own.
#[unsafe(no_mangle)]
extern "C" fn __cyg_profile_func_enter(_: *mut c_void, _: *mut c_void) {}
#[unsafe(no_mangle)]
extern "C" fn __cyg_profile_func_exit(_: *mut c_void, _: *mut c_void) {}

/// Tuning hints for a thread pool; musl starts one thread per request.
#[unsafe(no_mangle)]
extern "C" fn aio_init(_: *const c_void) {}

/// For leak checkers. This library keeps nothing that counts as a leak.
#[unsafe(no_mangle)]
extern "C" fn __libc_freeres() {}

#[unsafe(no_mangle)]
extern "C" fn dysize(year: c_int) -> c_int {
	if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) { 366 } else { 365 }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn wcschrnul(s: *const i32, c: i32) -> *mut i32 {
	// SAFETY: `s` is a wide string by contract.
	unsafe {
		let mut p = s;
		while *p != 0 && *p != c {
			p = p.add(1);
		}
		p.cast_mut()
	}
}

#[unsafe(no_mangle)]
extern "C" fn __isascii_l(c: c_int, _: *mut c_void) -> c_int {
	(c & !0x7f == 0) as c_int
}
#[unsafe(no_mangle)]
extern "C" fn __toascii_l(c: c_int, _: *mut c_void) -> c_int {
	c & 0x7f
}

// ---- Data ---------------------------------------------------------------------

/// Pointers to constants, which may be shared.
#[repr(transparent)]
struct Shared<T>(T);
// SAFETY: only used for pointers to string constants, which nobody changes.
unsafe impl<T> Sync for Shared<T> {}

#[unsafe(no_mangle)]
static h_errlist: Shared<[*const c_char; 5]> = Shared([
	c"Resolver Error 0 (no error)".as_ptr(),
	c"Unknown host".as_ptr(),
	c"Host name lookup failure".as_ptr(),
	c"Unknown server error".as_ptr(),
	c"No address associated with name".as_ptr(),
]);
#[unsafe(no_mangle)]
static h_nerr: c_int = 5;
#[unsafe(no_mangle)]
static _nl_default_dirname: [u8; 18] = *b"/usr/share/locale\0";
#[unsafe(no_mangle)]
static _libc_intl_domainname: [u8; 5] = *b"libc\0";
/// Programs add one to make gettext forget cached texts; musl looks at the
/// locale each time.
#[unsafe(no_mangle)]
static mut _nl_msg_cat_cntr: c_int = 0;
#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
static mut __fpu_control: c_uint = 0;
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
static mut __fpu_control: u16 = 0x37f;

// ---- Base64 -------------------------------------------------------------------

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The length of the text, or -1 when it does not fit with its NUL.
#[unsafe(no_mangle)]
unsafe extern "C" fn __b64_ntop(src: *const u8, n: usize, dst: *mut c_char, size: usize) -> c_int {
	let len = n.div_ceil(3).saturating_mul(4);
	if len >= size {
		return -1;
	}
	// SAFETY: `src` has `n` bytes, and the result was found to fit.
	unsafe {
		let mut out = dst.cast::<u8>();
		let mut i = 0;
		while i < n {
			let have = (n - i).min(3);
			let mut v = 0u32;
			for k in 0..3 {
				v = v << 8 | if k < have { *src.add(i + k) as u32 } else { 0 };
			}
			for k in 0..4 {
				*out = if k <= have { DIGITS[(v >> (18 - 6 * k)) as usize & 63] } else { b'=' };
				out = out.add(1);
			}
			i += 3;
		}
		*out = 0;
	}
	len as c_int
}

/// The number of bytes, or -1 for bad text or too little room. Without a buffer
/// it only counts. White space may stand anywhere.
#[unsafe(no_mangle)]
unsafe extern "C" fn __b64_pton(src: *const c_char, dst: *mut u8, size: usize) -> c_int {
	// SAFETY: `src` is a C string by contract.
	let mut text = unsafe { bytes(src) }.iter().copied().filter(|c| !matches!(c, b' ' | 9..=13));
	let (mut v, mut digits, mut n) = (0u32, 0, 0usize);
	let mut padding = 0;
	for c in text.by_ref() {
		if c == b'=' {
			padding = 1;
			break;
		}
		let Some(d) = DIGITS.iter().position(|&x| x == c) else { return -1 };
		v = v << 6 | d as u32;
		digits += 1;
		if digits % 4 != 1 {
			let shift = 6 - 2 * ((digits + 3) % 4);
			if !dst.is_null() {
				if n >= size {
					return -1;
				}
				// SAFETY: just checked to lie inside the buffer.
				unsafe { *dst.add(n) = (v >> shift) as u8 };
			}
			n += 1;
		}
	}
	for c in text {
		if c != b'=' {
			return -1;
		}
		padding += 1;
	}
	// What the last digit says beyond the last byte has to be zero.
	let spare = match digits % 4 {
		0 => 0,
		2 => v & 15,
		3 => v & 3,
		_ => return -1,
	};
	if padding != (4 - digits % 4) % 4 || spare != 0 && !dst.is_null() {
		return -1;
	}
	n as c_int
}

// ---- Time ---------------------------------------------------------------------

/// Observed on glibc 2.44: bases 1 to 10 are the kernel's clocks 0 to 9.
#[unsafe(no_mangle)]
unsafe extern "C" fn timespec_getres(t: *mut Timespec, base: c_int) -> c_int {
	// SAFETY: `t` is null or writable, which clock_getres accepts.
	if (1..=10).contains(&base) && unsafe { musl::clock_getres(base - 1, t) } == 0 { base } else { 0 }
}

/// `struct timex` up to the time.
#[repr(C)]
struct Timex {
	modes: c_uint,
	offset: c_long,
	freq: c_long,
	maxerror: c_long,
	esterror: c_long,
	status: c_int,
	constant: c_long,
	precision: c_long,
	tolerance: c_long,
	time: [c_long; 2],
	rest: [c_long; 9],
	tai: c_int,
	pad: [c_int; 11],
}

#[repr(C)]
struct NtpTime {
	time: [c_long; 2],
	maxerror: c_long,
	esterror: c_long,
	tai: c_long,
	reserved: [c_long; 4],
}

abi::layout! {
	Timex = "struct timex" { time = "time", tai = "tai" };
	NtpTime = "struct ntptimeval" { tai = "tai" };
}

unsafe fn ntp(out: *mut NtpTime, all: bool) -> c_int {
	// SAFETY: all-zero is a valid Timex and asks for the values only; `out` is
	// writable, up to `esterror` for the older function.
	unsafe {
		let mut t = core::mem::zeroed::<Timex>();
		let state = musl::adjtimex((&raw mut t).cast());
		(*out).time = t.time;
		(*out).maxerror = t.maxerror;
		(*out).esterror = t.esterror;
		if all {
			(*out).tai = t.tai as c_long;
			(*out).reserved = [0; 4];
		}
		state
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntp_gettime(out: *mut NtpTime) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { ntp(out, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntp_gettimex(out: *mut NtpTime) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { ntp(out, true) }
}

/// The error is the result and not in `getdate_err`.
#[unsafe(no_mangle)]
unsafe extern "C" fn getdate_r(s: *const c_char, out: *mut [u64; 7]) -> c_int {
	const _: () = assert!(abi::measured("size struct tm") == size_of::<[u64; 7]>());
	static LOCK: Lock = Lock::new();
	let _g = LOCK.lock();
	// SAFETY: musl's static result is used under the lock.
	unsafe {
		let r = musl::getdate(s).cast::<[u64; 7]>();
		if r.is_null() {
			return musl::getdate_err;
		}
		*out = *r;
	}
	0
}

// ---- Users, terminals, host -----------------------------------------------------

/// Writes the user's line of /etc/passwd. The caller cannot say how large the
/// buffer is, which is why nobody should call this.
#[unsafe(no_mangle)]
unsafe extern "C" fn getpw(uid: c_uint, out: *mut c_char) -> c_int {
	if out.is_null() {
		return util::fail(EINVAL);
	}
	let mut p = core::mem::MaybeUninit::<crate::reentrant::Passwd>::uninit();
	let mut buf = [0 as c_char; 2048];
	let mut found = core::ptr::null_mut();
	// SAFETY: valid buffers with their sizes; the record's strings are in `buf`.
	unsafe {
		let e = musl::getpwuid_r(uid, p.as_mut_ptr().cast(), buf.as_mut_ptr(), buf.len(), &mut found);
		if e != 0 || found.is_null() {
			if e != 0 {
				util::set_errno(e);
			}
			return -1;
		}
		let p = p.assume_init();
		crate::printf::sprintf(out, c"%s:%s:%u:%u:%s:%s:%s".as_ptr(), p.name, p.passwd, p.uid, p.gid, p.gecos, p.dir, p.shell);
	}
	0
}

#[unsafe(no_mangle)]
extern "C" fn getpt() -> c_int {
	const O_RDWR: c_int = 2;
	// SAFETY: takes flags only.
	unsafe { musl::posix_openpt(O_RDWR) }
}

/// Copies between `struct utmp` and `struct utmpx`, which are the same.
#[unsafe(no_mangle)]
unsafe extern "C" fn getutmp(x: *const c_void, u: *mut c_void) {
	const SIZE: usize = abi::measured("size struct utmp");
	const _: () = assert!(SIZE == abi::measured("size struct utmpx"));
	// SAFETY: both records have this size.
	unsafe { core::ptr::copy(x.cast::<u8>(), u.cast(), SIZE) };
}

const HOSTID: *const c_char = c"/etc/hostid".as_ptr();

/// musl always answers 0. glibc reads the number that sethostid stored, and
/// without one makes it from the host's IPv4 address.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostid() -> c_long {
	const CLOEXEC: c_int = 0o2000000;
	let mut id = 0i32;
	// SAFETY: valid strings and buffers with their sizes. A `struct hostent`
	// of musl keeps its list of addresses at offset 24.
	unsafe {
		let fd = musl::open(HOSTID, CLOEXEC);
		if fd >= 0 {
			let n = musl::read(fd, (&raw mut id).cast(), 4);
			musl::close(fd);
			if n == 4 {
				return id as c_long;
			}
		}
		let mut name = [0 as c_char; 65];
		if musl::gethostname(name.as_mut_ptr(), name.len() - 1) != 0 || name[0] == 0 {
			return 0;
		}
		let (mut host, mut buf) = ([0usize; 4], [0u64; 128]);
		let (mut found, mut e) = (core::ptr::null_mut(), 0);
		const AF_INET: c_int = 2;
		let r = musl::gethostbyname2_r(
			name.as_ptr(),
			AF_INET,
			host.as_mut_ptr().cast(),
			buf.as_mut_ptr().cast(),
			size_of_val(&buf),
			&mut found,
			&mut e,
		);
		if r != 0 || found.is_null() {
			return 0;
		}
		let first = *(host[3] as *const *const u32);
		first.read_unaligned().rotate_left(16) as i32 as c_long
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sethostid(id: c_long) -> c_int {
	const FLAGS: c_int = 0o2001101;
	let id = id as i32;
	// SAFETY: a valid path and buffer.
	unsafe {
		let fd = musl::open(HOSTID, FLAGS, 0o644 as c_int);
		if fd < 0 {
			return -1;
		}
		let n = musl::write(fd, (&raw const id).cast(), 4);
		musl::close(fd);
		if n == 4 { 0 } else { -1 }
	}
}

// ---- Sockets --------------------------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn isfdtype(fd: c_int, kind: c_int) -> c_int {
	const S_IFMT: u32 = 0o170000;
	let mut st = core::mem::MaybeUninit::<abi::Stat>::uninit();
	// SAFETY: fstat fills in the record when it succeeds.
	unsafe { if musl::fstat(fd, st.as_mut_ptr()) != 0 { -1 } else { (st.assume_init().mode & S_IFMT == kind as u32) as c_int } }
}

/// Binds to a free port below 1024 that is not one of the well-known ones.
#[unsafe(no_mangle)]
unsafe extern "C" fn bindresvport(fd: c_int, addr: *mut [u8; 16]) -> c_int {
	const EADDRINUSE: c_int = 98;
	const EPFNOSUPPORT: c_int = 96;
	const AF_INET: u16 = 2;
	const FIRST: u32 = 512;
	const COUNT: u32 = 512;
	let mut own = [0u8; 16];
	own[..2].copy_from_slice(&AF_INET.to_ne_bytes());
	// SAFETY: `addr` is null or a struct sockaddr_in.
	unsafe {
		let addr = if addr.is_null() { &mut own } else { &mut *addr };
		if u16::from_ne_bytes([addr[0], addr[1]]) != AF_INET {
			return util::fail(EPFNOSUPPORT);
		}
		let start = crate::random::arc4random() % COUNT;
		for i in 0..COUNT {
			let port = (FIRST + (start + i) % COUNT) as u16;
			addr[2..4].copy_from_slice(&port.to_be_bytes());
			if musl::bind(fd, addr.as_ptr().cast(), 16) == 0 {
				return 0;
			}
			if util::errno() != EADDRINUSE {
				return -1;
			}
		}
	}
	-1
}

// ---- Signals ----------------------------------------------------------------------

/// The BSD functions know the first 32 signals only.
fn mask(how: c_int, m: c_uint) -> c_int {
	let (new, mut old) = ([m as u64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], [0u64; 16]);
	const _: () = assert!(abi::measured("size sigset_t") == 128);
	// SAFETY: two complete signal sets.
	if unsafe { musl::sigprocmask(how, new.as_ptr().cast(), old.as_mut_ptr().cast()) } != 0 { -1 } else { old[0] as c_int }
}

#[unsafe(no_mangle)]
extern "C" fn sigblock(m: c_int) -> c_int {
	mask(0, m as c_uint)
}
#[unsafe(no_mangle)]
extern "C" fn sigsetmask(m: c_int) -> c_int {
	mask(2, m as c_uint)
}
#[unsafe(no_mangle)]
extern "C" fn siggetmask() -> c_int {
	mask(0, 0)
}

#[repr(C)]
struct Sigaction {
	handler: usize,
	mask: [u64; 16],
	flags: c_int,
	restorer: usize,
}
abi::layout! {
	Sigaction = "struct sigaction" { mask = "sa_mask", flags = "sa_flags" };
}

/// The handler runs once, with its signal not blocked, and system calls are not
/// restarted.
#[unsafe(no_mangle)]
unsafe extern "C" fn sysv_signal(sig: c_int, handler: usize) -> usize {
	const SA_RESETHAND_NODEFER: c_int = 0xC000_0000_u32 as c_int;
	const SIG_ERR: usize = usize::MAX;
	if handler == SIG_ERR {
		util::set_errno(EINVAL);
		return SIG_ERR;
	}
	let new = Sigaction { handler, mask: [0; 16], flags: SA_RESETHAND_NODEFER, restorer: 0 };
	let mut old = Sigaction { handler: 0, mask: [0; 16], flags: 0, restorer: 0 };
	// SAFETY: two complete records; the handler is the caller's.
	if unsafe { musl::sigaction(sig, (&raw const new).cast(), (&raw mut old).cast()) } != 0 { SIG_ERR } else { old.handler }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgkill(group: c_int, thread: c_int, sig: c_int) -> c_int {
	// SAFETY: takes numbers only.
	unsafe { musl::syscall(abi::SYS_TGKILL, group, thread, sig) as c_int }
}

/// Sets a soft limit; the names of <sys/vlimit.h> count from 1.
#[unsafe(no_mangle)]
unsafe extern "C" fn vlimit(what: c_int, value: c_int) -> c_int {
	const LAST: c_int = 6;
	if !(1..=LAST).contains(&what) {
		return util::fail(EINVAL);
	}
	let mut l = [0u64; 2];
	// SAFETY: a complete struct rlimit.
	unsafe {
		if musl::getrlimit(what - 1, &mut l) != 0 {
			return -1;
		}
		l[0] = value as i64 as u64;
		musl::setrlimit(what - 1, &l)
	}
}

// ---- Directories and streams --------------------------------------------------------

type Select = unsafe extern "C" fn(*const abi::Dirent) -> c_int;
type Compare = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;

/// `scandir` for a path relative to a directory. The list and its entries are
/// for the caller to free.
#[unsafe(no_mangle)]
unsafe extern "C" fn scandirat(
	dir: c_int,
	path: *const c_char,
	out: *mut *mut *mut abi::Dirent,
	select: Option<Select>,
	compare: Option<Compare>,
) -> c_int {
	const FLAGS: c_int = 0o2000000 | abi::measured("const O_DIRECTORY") as c_int;
	const ENOMEM: c_int = 12;
	// SAFETY: the stream is ours; entries stay valid until the next readdir.
	unsafe {
		let fd = musl::openat(dir, path, FLAGS);
		if fd < 0 {
			return -1;
		}
		let d = musl::fdopendir(fd);
		if d.is_null() {
			let e = util::errno();
			musl::close(fd);
			return util::fail(e);
		}
		let before = util::errno();
		let (mut list, mut n, mut room) = (core::ptr::null_mut::<*mut abi::Dirent>(), 0usize, 0usize);
		let error = loop {
			util::set_errno(0);
			let e = musl::readdir(d);
			if e.is_null() {
				break util::errno();
			}
			if select.is_some_and(|f| f(e) == 0) {
				continue;
			}
			if n == room {
				room = room * 2 + 8;
				let more = musl::realloc(list.cast(), room * size_of::<usize>()).cast();
				if more == core::ptr::null_mut::<*mut abi::Dirent>() {
					break ENOMEM;
				}
				list = more;
			}
			let size = (*e).reclen as usize;
			let copy = musl::malloc(size);
			if copy.is_null() {
				break ENOMEM;
			}
			core::ptr::copy_nonoverlapping(e.cast::<u8>(), copy.cast(), size);
			*list.add(n) = copy.cast();
			n += 1;
		};
		musl::closedir(d);
		if error != 0 {
			for i in 0..n {
				musl::free((*list.add(i)).cast());
			}
			musl::free(list.cast());
			return util::fail(error);
		}
		util::set_errno(before);
		if let Some(f) = compare
			&& n > 1
		{
			musl::qsort(list.cast(), n, size_of::<usize>(), f);
		}
		*out = list;
		n as c_int
	}
}

/// musl has no list of its streams that others can walk, so this writes out
/// what they hold and leaves them open.
#[unsafe(no_mangle)]
extern "C" fn fcloseall() -> c_int {
	// SAFETY: null means every stream.
	unsafe { musl::fflush(core::ptr::null_mut()) }
}

// ---- Memory protection keys -----------------------------------------------------------

/// The register with two bits per key, when the kernel has turned it on.
#[cfg(target_arch = "x86_64")]
mod rights {
	use core::arch::asm;

	pub fn there() -> bool {
		const OSPKE: u32 = 1 << 4;
		core::arch::x86_64::__get_cpuid_max(0).0 >= 7 && core::arch::x86_64::__cpuid_count(7, 0).ecx & OSPKE != 0
	}
	pub fn get() -> u32 {
		let v: u32;
		// SAFETY: `there` said that the instruction exists.
		unsafe { asm!("rdpkru", out("eax") v, in("ecx") 0, out("edx") _, options(nomem, nostack)) };
		v
	}
	pub fn set(v: u32) {
		// SAFETY: as above; the caller of pkey_set wants the new rights.
		unsafe { asm!("wrpkru", in("eax") v, in("ecx") 0, in("edx") 0, options(nostack)) };
	}
}
#[cfg(not(target_arch = "x86_64"))]
mod rights {
	pub fn there() -> bool {
		false
	}
	pub fn get() -> u32 {
		0
	}
	pub fn set(_: u32) {}
}

#[unsafe(no_mangle)]
extern "C" fn pkey_get(key: c_int) -> c_int {
	if !(0..16).contains(&key) {
		return util::fail(EINVAL);
	}
	if !rights::there() {
		return util::fail(ENOSYS);
	}
	(rights::get() >> (2 * key) & 3) as c_int
}

#[unsafe(no_mangle)]
extern "C" fn pkey_set(key: c_int, new: c_uint) -> c_int {
	if !(0..16).contains(&key) || new > 3 {
		return util::fail(EINVAL);
	}
	if !rights::there() {
		return util::fail(ENOSYS);
	}
	rights::set(rights::get() & !(3 << (2 * key)) | new << (2 * key));
	0
}

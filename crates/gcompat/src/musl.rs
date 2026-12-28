//! Everything this library uses from musl, and nothing else.
//!
//! Never declare a function here that this library exports itself: the call
//! would come back to us. Use `next!` for those. `cargo xtask check` watches it.

use crate::abi::{Dirent, DlPhdrInfo, PthreadAttr, PthreadCond, PthreadMutex, Stat, Timespec};
use core::ffi::{VaList, c_char, c_int, c_long, c_uint, c_ulong, c_void};

type File = c_void;
type Dir = c_void;
type Wchar = i32;
type Wint = u32;

unsafe extern "C" {
	// Memory
	pub fn malloc(n: usize) -> *mut c_void;
	pub fn calloc(n: usize, size: usize) -> *mut c_void;
	pub fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
	pub fn free(p: *mut c_void);
	pub fn posix_memalign(p: *mut *mut c_void, align: usize, n: usize) -> c_int;
	pub fn memalign(align: usize, n: usize) -> *mut c_void;
	pub fn mprotect(p: *mut c_void, n: usize, prot: c_int) -> c_int;
	pub fn explicit_bzero(p: *mut c_void, n: usize);
	pub fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
	pub fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
	pub fn mempcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
	pub fn memset(d: *mut c_void, c: c_int, n: usize) -> *mut c_void;

	// Process
	pub fn abort() -> !;
	pub fn getenv(n: *const c_char) -> *mut c_char;
	pub fn getpid() -> c_int;
	pub fn gettid() -> c_int;
	pub fn getauxval(kind: c_ulong) -> c_ulong;
	pub fn getuid() -> c_uint;
	pub fn getgid() -> c_uint;
	pub fn getegid() -> c_uint;
	pub fn getgroups(n: c_int, out: *mut c_uint) -> c_int;
	pub fn getrlimit(what: c_int, out: *mut [u64; 2]) -> c_int;
	pub fn getpagesize() -> c_int;
	pub fn getrandom(p: *mut c_void, n: usize, flags: c_uint) -> isize;
	pub fn confstr(name: c_int, d: *mut c_char, n: usize) -> usize;
	pub fn gethostname(d: *mut c_char, n: usize) -> c_int;
	pub fn getdomainname(d: *mut c_char, n: usize) -> c_int;
	pub fn getlogin_r(d: *mut c_char, n: usize) -> c_int;
	pub fn syscall(n: c_long, ...) -> c_long;
	pub fn setrlimit(what: c_int, l: *const [u64; 2]) -> c_int;
	pub fn sigprocmask(how: c_int, new: *const c_void, old: *mut c_void) -> c_int;
	pub fn sigaction(sig: c_int, new: *const c_void, old: *mut c_void) -> c_int;
	pub fn qsort(p: *mut c_void, n: usize, size: usize, f: unsafe extern "C" fn(*const c_void, *const c_void) -> c_int);
	pub fn sigpause(sig: c_int) -> c_int;
	pub fn sigsuspend(set: *const c_void) -> c_int;
	pub fn clock_gettime(clock: c_int, t: *mut Timespec) -> c_int;
	pub fn clock_getres(clock: c_int, t: *mut Timespec) -> c_int;
	pub fn adjtimex(t: *mut c_void) -> c_int;
	pub fn getdate(s: *const c_char) -> *mut c_void;
	pub static getdate_err: c_int;
	pub fn posix_spawnattr_getsigdefault(a: *const c_void, set: *mut c_void) -> c_int;
	pub fn posix_spawnattr_getsigmask(a: *const c_void, set: *mut c_void) -> c_int;
	pub fn posix_spawnattr_getpgroup(a: *const c_void, group: *mut c_int) -> c_int;
	pub fn execve(path: *const c_char, argv: *const *mut c_char, envp: *const *mut c_char) -> c_int;
	pub fn execvpe(file: *const c_char, argv: *const *mut c_char, envp: *const *mut c_char) -> c_int;
	pub fn waitpid(pid: c_int, status: *mut c_int, flags: c_int) -> c_int;
	pub fn _exit(status: c_int) -> !;
	pub fn setsid() -> c_int;
	pub fn setpgid(pid: c_int, group: c_int) -> c_int;
	pub fn getpgid(pid: c_int) -> c_int;
	pub fn tcsetpgrp(fd: c_int, group: c_int) -> c_int;
	pub fn chdir(path: *const c_char) -> c_int;
	pub fn fchdir(fd: c_int) -> c_int;
	pub fn dup2(from: c_int, to: c_int) -> c_int;
	pub fn fcntl(fd: c_int, what: c_int, ...) -> c_int;
	pub fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
	pub fn munmap(at: *mut c_void, n: usize) -> c_int;
	pub fn __cxa_atexit(f: Option<unsafe extern "C" fn(*mut c_void)>, arg: *mut c_void, dso: *mut c_void) -> c_int;
	pub fn __assert_fail(expr: *const c_char, file: *const c_char, line: c_int, func: *const c_char) -> !;
	pub fn __errno_location() -> *mut c_int;
	pub fn __h_errno_location() -> *mut c_int;
	pub static program_invocation_name: *mut c_char;
	pub static program_invocation_short_name: *mut c_char;
	pub static mut optind: c_int;
	pub fn getopt_long(argc: c_int, argv: *const *mut c_char, short: *const c_char, long: *const c_void, index: *mut c_int) -> c_int;

	// Loader
	pub fn dlerror() -> *mut c_char;
	pub fn dlsym(h: *mut c_void, name: *const c_char) -> *mut c_void;
	pub fn dladdr(p: *const c_void, info: *mut c_void) -> c_int;
	pub fn dlinfo(h: *mut c_void, what: c_int, out: *mut c_void) -> c_int;
	pub fn dl_iterate_phdr(f: unsafe extern "C" fn(*mut DlPhdrInfo, usize, *mut c_void) -> c_int, data: *mut c_void) -> c_int;

	// Files
	pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
	pub fn openat(dir: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
	pub fn close(fd: c_int) -> c_int;
	pub fn read(fd: c_int, p: *mut c_void, n: usize) -> isize;
	pub fn pread(fd: c_int, p: *mut c_void, n: usize, at: i64) -> isize;
	pub fn write(fd: c_int, p: *const c_void, n: usize) -> isize;
	pub fn lseek(fd: c_int, at: i64, from: c_int) -> i64;
	pub fn ioctl(fd: c_int, what: c_int, ...) -> c_int;
	pub fn posix_openpt(flags: c_int) -> c_int;
	pub fn fstat(fd: c_int, out: *mut Stat) -> c_int;
	pub fn stat(path: *const c_char, out: *mut Stat) -> c_int;
	pub fn lstat(path: *const c_char, out: *mut Stat) -> c_int;
	pub fn readlink(path: *const c_char, d: *mut c_char, n: usize) -> isize;
	pub fn readlinkat(dir: c_int, path: *const c_char, d: *mut c_char, n: usize) -> isize;
	pub fn realpath(path: *const c_char, d: *mut c_char) -> *mut c_char;
	pub fn getcwd(d: *mut c_char, n: usize) -> *mut c_char;
	pub fn ttyname_r(fd: c_int, d: *mut c_char, n: usize) -> c_int;
	pub fn ptsname_r(fd: c_int, d: *mut c_char, n: usize) -> c_int;
	pub fn tmpnam(d: *mut c_char) -> *mut c_char;
	pub fn opendir(path: *const c_char) -> *mut Dir;
	pub fn fdopendir(fd: c_int) -> *mut Dir;
	pub fn readdir(d: *mut Dir) -> *mut Dirent;
	pub fn closedir(d: *mut Dir) -> c_int;
	pub fn getdents(fd: c_int, p: *mut c_void, n: usize) -> c_int;
	pub fn socket(family: c_int, kind: c_int, proto: c_int) -> c_int;
	pub fn bind(fd: c_int, to: *const c_void, len: c_uint) -> c_int;
	pub fn setsockopt(fd: c_int, level: c_int, what: c_int, v: *const c_void, n: c_uint) -> c_int;
	pub fn getsockopt(fd: c_int, level: c_int, what: c_int, v: *mut c_void, n: *mut c_uint) -> c_int;
	pub fn connect(fd: c_int, to: *const c_void, len: c_uint) -> c_int;
	pub fn poll(fds: *mut c_void, n: usize, ms: c_int) -> c_int;
	pub fn ppoll(fds: *mut c_void, n: usize, t: *const c_void, mask: *const c_void) -> c_int;
	pub fn mq_open(name: *const c_char, flags: c_int, ...) -> c_int;

	// Streams
	pub static stdin: *mut File;
	pub static stdout: *mut File;
	pub static stderr: *mut File;
	pub fn fclose(f: *mut File) -> c_int;
	pub fn fflush(f: *mut File) -> c_int;
	pub fn ferror(f: *mut File) -> c_int;
	pub fn fputs(s: *const c_char, f: *mut File) -> c_int;
	pub fn fwrite(p: *const c_void, size: usize, n: usize, f: *mut File) -> usize;
	pub fn fread(p: *mut c_void, size: usize, n: usize, f: *mut File) -> usize;
	pub fn fread_unlocked(p: *mut c_void, size: usize, n: usize, f: *mut File) -> usize;
	pub fn fgets(d: *mut c_char, n: c_int, f: *mut File) -> *mut c_char;
	pub fn fgets_unlocked(d: *mut c_char, n: c_int, f: *mut File) -> *mut c_char;
	pub fn fgetws(d: *mut Wchar, n: c_int, f: *mut File) -> *mut Wchar;
	pub fn fgetws_unlocked(d: *mut Wchar, n: c_int, f: *mut File) -> *mut Wchar;
	pub fn getchar() -> c_int;
	pub fn ftello(f: *mut File) -> i64;
	pub fn fseeko(f: *mut File, at: i64, from: c_int) -> c_int;
	pub fn flockfile(f: *mut File);
	pub fn funlockfile(f: *mut File);
	pub fn open_memstream(p: *mut *mut c_char, n: *mut usize) -> *mut File;
	pub fn vfwprintf(f: *mut File, s: *const Wchar, ap: VaList) -> c_int;
	pub fn vswprintf(d: *mut Wchar, n: usize, s: *const Wchar, ap: VaList) -> c_int;
	pub fn vsyslog(level: c_int, s: *const c_char, ap: VaList);

	// Strings
	pub fn strlen(s: *const c_char) -> usize;
	pub fn strnlen(s: *const c_char, n: usize) -> usize;
	pub fn strcpy(d: *mut c_char, s: *const c_char) -> *mut c_char;
	pub fn stpcpy(d: *mut c_char, s: *const c_char) -> *mut c_char;
	pub fn strncpy(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char;
	pub fn stpncpy(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char;
	pub fn strcat(d: *mut c_char, s: *const c_char) -> *mut c_char;
	pub fn strncat(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char;
	pub fn strlcpy(d: *mut c_char, s: *const c_char, n: usize) -> usize;
	pub fn strlcat(d: *mut c_char, s: *const c_char, n: usize) -> usize;
	pub fn strsep(s: *mut *mut c_char, set: *const c_char) -> *mut c_char;
	pub fn strtol(s: *const c_char, end: *mut *mut c_char, base: c_int) -> c_long;
	pub fn strtoul(s: *const c_char, end: *mut *mut c_char, base: c_int) -> c_ulong;
	pub fn strtof(s: *const c_char, end: *mut *mut c_char) -> f32;
	pub fn strtod(s: *const c_char, end: *mut *mut c_char) -> f64;
	pub fn wcstol(s: *const Wchar, end: *mut *mut Wchar, base: c_int) -> c_long;
	pub fn wcstoul(s: *const Wchar, end: *mut *mut Wchar, base: c_int) -> c_ulong;
	pub fn wcstof(s: *const Wchar, end: *mut *mut Wchar) -> f32;
	pub fn wcstod(s: *const Wchar, end: *mut *mut Wchar) -> f64;
	pub fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int;
	pub fn strerror(e: c_int) -> *mut c_char;
	pub fn __xpg_strerror_r(e: c_int, d: *mut c_char, n: usize) -> c_int;
	pub fn wmemcpy(d: *mut Wchar, s: *const Wchar, n: usize) -> *mut Wchar;
	pub fn wmemmove(d: *mut Wchar, s: *const Wchar, n: usize) -> *mut Wchar;
	pub fn wmemset(d: *mut Wchar, c: Wchar, n: usize) -> *mut Wchar;
	pub fn wcslen(s: *const Wchar) -> usize;
	pub fn wcsnlen(s: *const Wchar, n: usize) -> usize;
	pub fn wcscpy(d: *mut Wchar, s: *const Wchar) -> *mut Wchar;
	pub fn wcpcpy(d: *mut Wchar, s: *const Wchar) -> *mut Wchar;
	pub fn wcsncpy(d: *mut Wchar, s: *const Wchar, n: usize) -> *mut Wchar;
	pub fn wcpncpy(d: *mut Wchar, s: *const Wchar, n: usize) -> *mut Wchar;
	pub fn wcscat(d: *mut Wchar, s: *const Wchar) -> *mut Wchar;
	pub fn wcsncat(d: *mut Wchar, s: *const Wchar, n: usize) -> *mut Wchar;
	pub fn wcrtomb(d: *mut c_char, c: Wchar, st: *mut c_void) -> usize;
	pub fn mbrtowc(d: *mut Wchar, s: *const c_char, n: usize, st: *mut c_void) -> usize;
	pub fn wctomb(d: *mut c_char, c: Wchar) -> c_int;
	pub fn mbstowcs(d: *mut Wchar, s: *const c_char, n: usize) -> usize;
	pub fn wcstombs(d: *mut c_char, s: *const Wchar, n: usize) -> usize;
	pub fn mbsrtowcs(d: *mut Wchar, s: *mut *const c_char, n: usize, st: *mut c_void) -> usize;
	pub fn mbsnrtowcs(d: *mut Wchar, s: *mut *const c_char, len: usize, n: usize, st: *mut c_void) -> usize;
	pub fn wcsrtombs(d: *mut c_char, s: *mut *const Wchar, n: usize, st: *mut c_void) -> usize;
	pub fn wcsnrtombs(d: *mut c_char, s: *mut *const Wchar, len: usize, n: usize, st: *mut c_void) -> usize;

	// Mathematics
	pub fn tgamma(x: f64) -> f64;
	pub fn tgammaf(x: f32) -> f32;
	pub fn fegetround() -> c_int;
	pub fn feraiseexcept(flags: c_int) -> c_int;
	pub static mut signgam: c_int;

	// Characters
	pub fn __ctype_get_mb_cur_max() -> usize;
	pub fn __ctype_b_loc() -> *mut *const u16;
	pub fn __ctype_tolower_loc() -> *mut *const i32;
	pub fn __ctype_toupper_loc() -> *mut *const i32;
	pub fn iswalnum(c: Wint) -> c_int;
	pub fn iswspace(c: Wint) -> c_int;
	pub fn towlower(c: Wint) -> Wint;
	pub fn wctype(name: *const c_char) -> c_ulong;
	pub fn iswctype(c: Wint, class: c_ulong) -> c_int;

	// Threads
	pub fn pthread_key_create(k: *mut u32, f: Option<unsafe extern "C" fn(*mut c_void)>) -> c_int;
	pub fn pthread_key_delete(k: u32) -> c_int;
	pub fn pthread_getspecific(k: u32) -> *mut c_void;
	pub fn pthread_setspecific(k: u32, v: *const c_void) -> c_int;
	pub fn pthread_attr_init(a: *mut PthreadAttr) -> c_int;
	pub fn pthread_attr_getdetachstate(a: *const PthreadAttr, out: *mut c_int) -> c_int;
	pub fn pthread_sigmask(how: c_int, new: *const c_void, old: *mut c_void) -> c_int;
	pub fn pthread_setcanceltype(new: c_int, old: *mut c_int) -> c_int;
	pub fn sched_setaffinity(pid: c_int, n: usize, set: *const c_void) -> c_int;
	pub fn pthread_attr_setstacksize(a: *mut PthreadAttr, n: usize) -> c_int;
	pub fn pthread_setattr_default_np(a: *const PthreadAttr) -> c_int;
	pub fn pthread_detach(t: *mut c_void) -> c_int;
	pub fn pthread_join(t: *mut c_void, r: *mut *mut c_void) -> c_int;
	pub fn pthread_timedjoin_np(t: *mut c_void, r: *mut *mut c_void, at: *const Timespec) -> c_int;
	pub fn pthread_cond_timedwait(c: *mut PthreadCond, m: *mut PthreadMutex, at: *const Timespec) -> c_int;
	pub fn pthread_rwlock_timedrdlock(l: *mut c_void, at: *const Timespec) -> c_int;
	pub fn pthread_rwlock_timedwrlock(l: *mut c_void, at: *const Timespec) -> c_int;
	pub fn sem_timedwait(s: *mut c_void, at: *const Timespec) -> c_int;
	pub fn _pthread_cleanup_push(r: *mut c_void, f: Option<unsafe extern "C" fn(*mut c_void)>, arg: *mut c_void);
	pub fn _pthread_cleanup_pop(r: *mut c_void, run: c_int);
	pub fn longjmp(b: *mut c_void, v: c_int) -> !;

	// Network and databases
	pub fn inet_pton(family: c_int, s: *const c_char, d: *mut c_void) -> c_int;
	pub fn inet_ntop(family: c_int, a: *const c_void, d: *mut c_char, n: c_uint) -> *const c_char;
	pub fn pthread_getcpuclockid(t: *mut c_void, clock: *mut c_int) -> c_int;
	pub fn recv(fd: c_int, p: *mut c_void, n: usize, flags: c_int) -> isize;
	pub fn recvfrom(fd: c_int, p: *mut c_void, n: usize, flags: c_int, from: *mut c_void, len: *mut c_uint) -> isize;
	pub fn getaddrinfo(node: *const c_char, service: *const c_char, hints: *const c_void, out: *mut *mut c_void) -> c_int;
	pub fn send(fd: c_int, p: *const c_void, n: usize, flags: c_int) -> isize;
	pub fn res_mkquery(
		op: c_int,
		name: *const c_char,
		class: c_int,
		kind: c_int,
		data: *const u8,
		len: c_int,
		rr: *const u8,
		out: *mut u8,
		n: c_int,
	) -> c_int;
	pub fn res_send(msg: *const u8, len: c_int, out: *mut u8, n: c_int) -> c_int;
	pub fn gethostbyname2_r(
		name: *const c_char,
		family: c_int,
		h: *mut c_void,
		buf: *mut c_char,
		n: usize,
		out: *mut *mut c_void,
		e: *mut c_int,
	) -> c_int;
	pub fn getpwuid_r(uid: c_uint, p: *mut c_void, buf: *mut c_char, n: usize, out: *mut *mut c_void) -> c_int;
	pub fn getpwent() -> *mut c_void;
	pub fn getgrent() -> *mut c_void;
	pub fn getprotoent() -> *mut c_void;
	pub fn fgetpwent(f: *mut File) -> *mut c_void;
	pub fn fgetgrent(f: *mut File) -> *mut c_void;
	pub fn fgetspent(f: *mut File) -> *mut c_void;
	pub fn getprotobyname(n: *const c_char) -> *mut c_void;
	pub fn getprotobynumber(n: c_int) -> *mut c_void;
	pub fn getutxent() -> *mut c_void;
	pub fn getutxid(u: *const c_void) -> *mut c_void;
	pub fn getutxline(u: *const c_void) -> *mut c_void;
	pub fn twalk(root: *const c_void, f: unsafe extern "C" fn(*const c_void, c_uint, c_int));
}

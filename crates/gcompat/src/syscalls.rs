//! Thin wrappers for system calls that musl has no function for.

use crate::{abi, musl, util};
use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

macro_rules! direct {
	($($name:ident($($a:ident: $t:ty),*) -> $r:ty = $n:ident;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t),*) -> $r {
			// SAFETY: the kernel checks the pointers and fails with EFAULT.
			unsafe { musl::syscall(abi::$n, $($a),*) as $r }
		}
	)*};
}

direct! {
	close_range(first: c_uint, last: c_uint, flags: c_int) -> c_int = SYS_CLOSE_RANGE;
	execveat(fd: c_int, path: *const c_char, argv: *const *mut c_char, envp: *const *mut c_char, flags: c_int) -> c_int = SYS_EXECVEAT;
	renameat2(a: c_int, old: *const c_char, b: c_int, new: *const c_char, flags: c_uint) -> c_int = SYS_RENAMEAT2;
	openat2(dir: c_int, path: *const c_char, how: *mut c_void, size: usize) -> c_int = SYS_OPENAT2;
	mseal(at: *mut c_void, len: usize, flags: c_ulong) -> c_int = SYS_MSEAL;
	getcpu(cpu: *mut c_uint, node: *mut c_uint) -> c_int = SYS_GETCPU;
	pidfd_open(pid: c_int, flags: c_uint) -> c_int = SYS_PIDFD_OPEN;
	pidfd_getfd(pidfd: c_int, fd: c_int, flags: c_uint) -> c_int = SYS_PIDFD_GETFD;
	pidfd_send_signal(pidfd: c_int, sig: c_int, info: *mut c_void, flags: c_uint) -> c_int = SYS_PIDFD_SEND_SIGNAL;
	process_madvise(pidfd: c_int, v: *const c_void, n: usize, advice: c_int, flags: c_uint) -> isize = SYS_PROCESS_MADVISE;
	process_mrelease(pidfd: c_int, flags: c_uint) -> c_int = SYS_PROCESS_MRELEASE;
	pkey_alloc(flags: c_uint, rights: c_uint) -> c_int = SYS_PKEY_ALLOC;
	pkey_free(key: c_int) -> c_int = SYS_PKEY_FREE;
	fsopen(name: *const c_char, flags: c_uint) -> c_int = SYS_FSOPEN;
	fsmount(fd: c_int, flags: c_uint, attrs: c_uint) -> c_int = SYS_FSMOUNT;
	fsconfig(fd: c_int, cmd: c_uint, key: *const c_char, v: *const c_void, aux: c_int) -> c_int = SYS_FSCONFIG;
	fspick(fd: c_int, path: *const c_char, flags: c_uint) -> c_int = SYS_FSPICK;
	move_mount(a: c_int, from: *const c_char, b: c_int, to: *const c_char, flags: c_uint) -> c_int = SYS_MOVE_MOUNT;
	open_tree(fd: c_int, path: *const c_char, flags: c_uint) -> c_int = SYS_OPEN_TREE;
	mount_setattr(fd: c_int, path: *const c_char, flags: c_uint, a: *mut c_void, size: usize) -> c_int = SYS_MOUNT_SETATTR;
}

#[cfg(target_arch = "x86_64")]
direct! {
	modify_ldt(what: c_int, at: *mut c_void, len: c_ulong) -> c_int = SYS_MODIFY_LDT;
}

/// A key of -1 means plain `mprotect`.
#[unsafe(no_mangle)]
unsafe extern "C" fn pkey_mprotect(at: *mut c_void, len: usize, prot: c_int, key: c_int) -> c_int {
	// SAFETY: the kernel checks the range.
	unsafe { if key == -1 { musl::mprotect(at, len, prot) } else { musl::syscall(abi::SYS_PKEY_MPROTECT, at, len, prot, key) as c_int } }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn epoll_pwait2(fd: c_int, events: *mut c_void, max: c_int, timeout: *const c_void, mask: *const c_void) -> c_int {
	const KERNEL_SIGSET: usize = 8;
	// SAFETY: the kernel checks the pointers.
	unsafe { musl::syscall(abi::SYS_EPOLL_PWAIT2, fd, events, max, timeout, mask, KERNEL_SIGSET) as c_int }
}

/// Closes every descriptor from `first` up. Cannot fail. Allocates nothing,
/// because the child of posix_spawn calls it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn closefrom(first: c_int) {
	const DIRECTORY: c_int = 0o2000000;
	const NAME: usize = core::mem::offset_of!(abi::Dirent, name);
	let first = first.max(0) as c_uint;
	// SAFETY: closing descriptors touches no memory of ours; the buffer is
	// passed with its size and holds whole entries.
	unsafe {
		if close_range(first, c_uint::MAX, 0) == 0 {
			return;
		}
		// Kernels before 5.9: read /proc/self/fd until a pass closes nothing.
		let dir = musl::open(c"/proc/self/fd".as_ptr(), DIRECTORY);
		if dir < 0 {
			util::fatal(format_args!("closefrom: cannot read /proc/self/fd"));
		}
		let mut closed = true;
		while closed {
			closed = false;
			musl::lseek(dir, 0, 0);
			let mut buf = [0u64; 128];
			loop {
				let n = musl::getdents(dir, buf.as_mut_ptr().cast(), size_of_val(&buf));
				if n <= 0 {
					break;
				}
				let mut at = 0;
				while at < n as usize {
					let e = buf.as_ptr().cast::<u8>().add(at);
					let name = util::bytes(e.add(NAME).cast());
					let fd = core::str::from_utf8(name).ok().and_then(|s| s.parse::<c_int>().ok());
					if let Some(fd) = fd.filter(|&fd| fd != dir && fd as c_uint >= first) {
						musl::close(fd);
						closed = true;
					}
					at += (*e.cast::<abi::Dirent>()).reclen as usize;
				}
			}
		}
		musl::close(dir);
	}
}

/// The process behind a pidfd, from its `Pid:` line in /proc.
#[unsafe(no_mangle)]
unsafe extern "C" fn pidfd_getpid(fd: c_int) -> c_int {
	const EBADF: c_int = 9;
	const EREMOTE: c_int = 66;
	const ESRCH: c_int = 3;
	let mut path = [0u8; 40];
	let mut text = [0u8; 1024];
	// SAFETY: both buffers are passed with their sizes.
	let n = unsafe {
		crate::printf::snprintf(path.as_mut_ptr().cast(), path.len(), c"/proc/self/fdinfo/%d".as_ptr(), fd);
		let f = if fd < 0 { -1 } else { musl::open(path.as_ptr().cast(), 0o2000000) };
		if f < 0 {
			return util::fail(EBADF);
		}
		let n = musl::read(f, text.as_mut_ptr().cast(), text.len());
		musl::close(f);
		n.max(0) as usize
	};
	let pid = core::str::from_utf8(&text[..n])
		.ok()
		.and_then(|t| t.lines().find_map(|l| l.strip_prefix("Pid:")).and_then(|v| v.trim().parse::<c_int>().ok()));
	match pid {
		None => util::fail(EBADF),
		Some(0) => util::fail(EREMOTE),
		Some(p) if p < 0 => util::fail(ESRCH),
		Some(p) => p,
	}
}

/// `flags` is glibc's addition to the plain system call.
#[unsafe(no_mangle)]
unsafe extern "C" fn getdirentries(fd: c_int, buf: *mut c_char, n: usize, base: *mut c_long) -> isize {
	const SEEK_CUR: c_int = 1;
	// SAFETY: `base` is a valid pointer by contract; the kernel checks `buf`.
	unsafe {
		let at = musl::lseek(fd, 0, SEEK_CUR);
		let r = musl::getdents(fd, buf.cast(), n.min(c_int::MAX as usize)) as isize;
		if r >= 0 && !base.is_null() {
			*base = at;
		}
		r
	}
}

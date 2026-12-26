//! posix_spawn with the actions and attributes that musl lacks.
//!
//! The list of actions is ours. When musl knows all of them, its posix_spawn
//! does the work; otherwise a forked child carries them out here.

use crate::next::next;
use crate::{abi, musl, util};
use alloc::boxed::Box;
use alloc::ffi::CString;
use alloc::vec::Vec;
use core::ffi::{CStr, c_char, c_int, c_long};
use core::sync::atomic::{AtomicI32, Ordering::Relaxed};

const EBADF: c_int = 9;
const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;

enum Action {
	Close(c_int),
	Dup2(c_int, c_int),
	Open(c_int, CString, c_int, u32),
	Chdir(CString),
	Fchdir(c_int),
	CloseFrom(c_int),
	Foreground(c_int),
}

/// `posix_spawn_file_actions_t`: two ints, a pointer and spare room.
#[repr(C)]
pub struct Actions {
	unused: [c_int; 2],
	list: *mut Vec<Action>,
	spare: [c_int; 16],
}
/// `posix_spawnattr_t` as musl lays it out. The last words are spare.
#[repr(C)]
pub struct Attr {
	front: [u64; 33],
	priority: c_int,
	policy: c_int,
	spare: [c_int; 14],
	/// SETCGROUP, which musl's flags have no room for.
	flags: c_int,
	cgroup: c_int,
}
abi::layout! {
	Actions = "posix_spawn_file_actions_t" {};
	Attr = "posix_spawnattr_t" {};
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawn_file_actions_init(a: *mut Actions) -> c_int {
	// SAFETY: `a` is writable.
	unsafe { a.write(Actions { unused: [0; 2], list: core::ptr::null_mut(), spare: [0; 16] }) };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawn_file_actions_destroy(a: *mut Actions) -> c_int {
	// SAFETY: `a` was initialised; the list is null or came from `add`.
	unsafe {
		if !(*a).list.is_null() {
			drop(Box::from_raw((*a).list));
			(*a).list = core::ptr::null_mut();
		}
	}
	0
}

/// # Safety
/// `a` was initialised by the function above.
unsafe fn add(a: *mut Actions, fd: c_int, new: Action) -> c_int {
	if fd < 0 {
		return EBADF;
	}
	// SAFETY: as described.
	unsafe {
		if (*a).list.is_null() {
			(*a).list = Box::into_raw(Box::default());
		}
		(*(*a).list).push(new);
	}
	0
}

macro_rules! actions {
	($($name:ident($($a:ident: $t:ty),*) $fd:expr => $new:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(actions: *mut Actions, $($a: $t),*) -> c_int {
			// SAFETY: the record is initialised and a path is a C string.
			unsafe { add(actions, $fd, $new) }
		}
	)*};
}
actions! {
	posix_spawn_file_actions_addclose(fd: c_int) fd => Action::Close(fd);
	posix_spawn_file_actions_adddup2(from: c_int, to: c_int) from.min(to) => Action::Dup2(from, to);
	posix_spawn_file_actions_addopen(fd: c_int, path: *const c_char, flags: c_int, mode: u32) fd => Action::Open(fd, CStr::from_ptr(path).into(), flags, mode);
	posix_spawn_file_actions_addchdir_np(path: *const c_char) 0 => Action::Chdir(CStr::from_ptr(path).into());
	posix_spawn_file_actions_addfchdir_np(fd: c_int) fd => Action::Fchdir(fd);
	posix_spawn_file_actions_addclosefrom_np(fd: c_int) fd => Action::CloseFrom(fd);
	posix_spawn_file_actions_addtcsetpgrp_np(fd: c_int) fd => Action::Foreground(fd);
}

// ---- Attributes ---------------------------------------------------------------------

const RESETIDS: c_int = 1;
const SETPGROUP: c_int = 2;
const SETSIGDEF: c_int = 4;
const SETSIGMASK: c_int = 8;
const SETSCHEDPARAM: c_int = 0x10;
const SETSCHEDULER: c_int = 0x20;
const SETSID: c_int = 0x80;
const SETCGROUP: c_int = 0x100;

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnattr_setflags(a: *mut Attr, flags: i16) -> c_int {
	let own = flags as c_int & SETCGROUP;
	// SAFETY: `a` was initialised by musl, which clears all of it.
	unsafe {
		let r = next!(posix_spawnattr_setflags: unsafe extern "C" fn(*mut Attr, i16) -> c_int)(a, flags & !(SETCGROUP as i16));
		if r == 0 {
			(*a).flags = own;
		}
		r
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnattr_getflags(a: *const Attr, flags: *mut i16) -> c_int {
	// SAFETY: as above.
	unsafe {
		let r = next!(posix_spawnattr_getflags: unsafe extern "C" fn(*const Attr, *mut i16) -> c_int)(a, flags);
		*flags |= (*a).flags as i16;
		r
	}
}

macro_rules! fields {
	($($get:ident $f:ident;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $get(a: *const Attr, v: *mut c_int) -> c_int {
			// SAFETY: passed on to the caller.
			unsafe { *v = (*a).$f };
			0
		}
	)*};
}
// musl refuses the scheduling attributes, though it has room for them.
fields! {
	posix_spawnattr_getcgroup_np cgroup;
	posix_spawnattr_getschedpolicy policy;
	posix_spawnattr_getschedparam priority;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnattr_setcgroup_np(a: *mut Attr, fd: c_int) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { (*a).cgroup = fd };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnattr_setschedpolicy(a: *mut Attr, policy: c_int) -> c_int {
	if !(0..=2).contains(&policy) {
		return EINVAL;
	}
	// SAFETY: passed on to the caller.
	unsafe { (*a).policy = policy };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnattr_setschedparam(a: *mut Attr, p: *const c_int) -> c_int {
	// SAFETY: `struct sched_param` begins with the priority.
	unsafe { (*a).priority = *p };
	0
}

// ---- Spawning ---------------------------------------------------------------------------

type Args = *const *mut c_char;
type Spawn = unsafe extern "C" fn(*mut c_int, *const c_char, *const Actions, *const Attr, Args, Args) -> c_int;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawn(
	pid: *mut c_int,
	path: *const c_char,
	fa: *const Actions,
	at: *const Attr,
	argv: Args,
	envp: Args,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { spawn(next!(posix_spawn: Spawn), false, pid, path, fa, at, argv, envp) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnp(
	pid: *mut c_int,
	file: *const c_char,
	fa: *const Actions,
	at: *const Attr,
	argv: Args,
	envp: Args,
) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { spawn(next!(posix_spawnp: Spawn), true, pid, file, fa, at, argv, envp) }
}

unsafe fn spawn(
	musl_spawn: Spawn,
	search: bool,
	pid: *mut c_int,
	path: *const c_char,
	fa: *const Actions,
	at: *const Attr,
	argv: Args,
	envp: Args,
) -> c_int {
	// SAFETY: the records are null or initialised; the rest is the caller's.
	unsafe {
		let list = fa.as_ref().and_then(|a| a.list.as_ref()).map_or(&[][..], |l| l);
		let mut flags = 0;
		if !at.is_null() {
			posix_spawnattr_getflags(at, &mut flags);
		}
		let ours = list.iter().any(|a| matches!(a, Action::CloseFrom(_) | Action::Foreground(_)))
			|| flags as c_int & (SETCGROUP | SETSCHEDPARAM | SETSCHEDULER) != 0;
		if ours {
			return with_fork(search, pid, path, list, at, flags as c_int, argv, envp);
		}
		if list.is_empty() {
			return musl_spawn(pid, path, core::ptr::null(), at, argv, envp);
		}
		// Translate for musl.
		type Fa = *mut Actions;
		let mut copy = core::mem::MaybeUninit::<Actions>::uninit();
		let c = copy.as_mut_ptr();
		next!(posix_spawn_file_actions_init: unsafe extern "C" fn(Fa) -> c_int)(c);
		let mut r = 0;
		for a in list {
			r = match a {
				Action::Close(fd) => next!(posix_spawn_file_actions_addclose: unsafe extern "C" fn(Fa, c_int) -> c_int)(c, *fd),
				Action::Dup2(a, b) => next!(posix_spawn_file_actions_adddup2: unsafe extern "C" fn(Fa, c_int, c_int) -> c_int)(c, *a, *b),
				Action::Open(fd, p, flags, mode) => {
					type Open = unsafe extern "C" fn(Fa, c_int, *const c_char, c_int, u32) -> c_int;
					next!(posix_spawn_file_actions_addopen: Open)(c, *fd, p.as_ptr(), *flags, *mode)
				}
				Action::Chdir(p) => {
					next!(posix_spawn_file_actions_addchdir_np: unsafe extern "C" fn(Fa, *const c_char) -> c_int)(c, p.as_ptr())
				}
				Action::Fchdir(fd) => next!(posix_spawn_file_actions_addfchdir_np: unsafe extern "C" fn(Fa, c_int) -> c_int)(c, *fd),
				Action::CloseFrom(_) | Action::Foreground(_) => 0,
			};
			if r != 0 {
				break;
			}
		}
		if r == 0 {
			r = musl_spawn(pid, path, c, at, argv, envp);
		}
		next!(posix_spawn_file_actions_destroy: unsafe extern "C" fn(Fa) -> c_int)(c);
		r
	}
}

/// The kernel's `struct clone_args`.
#[repr(C)]
#[derive(Default)]
struct CloneArgs {
	flags: u64,
	pidfd: u64,
	child_tid: u64,
	parent_tid: u64,
	exit_signal: u64,
	stack: u64,
	stack_size: u64,
	tls: u64,
	set_tid: u64,
	set_tid_size: u64,
	cgroup: u64,
}

const CLONE_VFORK: u64 = 0x4000;
const CLONE_INTO_CGROUP: u64 = 0x2_0000_0000;
const SIGCHLD: u64 = 17;

unsafe fn with_fork(
	search: bool,
	pid: *mut c_int,
	path: *const c_char,
	list: &[Action],
	at: *const Attr,
	flags: c_int,
	argv: Args,
	envp: Args,
) -> c_int {
	const PAGE: usize = 4096;
	const READ_WRITE: c_int = 3;
	const SHARED_ANONYMOUS: c_int = 0x21;
	const SIG_SETMASK: c_int = 2;
	let (all, mut old) = ([u64::MAX; 16], [0u64; 16]);
	// SAFETY: the child has its own copy of the memory and only makes system
	// calls, so locks that other threads held do not matter. The parent sleeps
	// until the child has called exec or exit, and then reads the error.
	unsafe {
		let page = musl::mmap(core::ptr::null_mut(), PAGE, READ_WRITE, SHARED_ANONYMOUS, -1, 0);
		if page as isize == -1 {
			return ENOMEM;
		}
		let error = &*page.cast::<AtomicI32>();
		musl::pthread_sigmask(SIG_SETMASK, all.as_ptr().cast(), old.as_mut_ptr().cast());
		let before = util::errno();
		let child = if flags & SETCGROUP != 0 {
			let a = CloneArgs {
				flags: CLONE_VFORK | CLONE_INTO_CGROUP,
				exit_signal: SIGCHLD,
				cgroup: (*at).cgroup as u64,
				..Default::default()
			};
			musl::syscall(abi::SYS_CLONE3, &raw const a, size_of::<CloneArgs>())
		} else {
			musl::syscall(abi::SYS_CLONE, CLONE_VFORK | SIGCHLD, 0usize, 0usize, 0usize, 0usize)
		};
		if child == 0 {
			let e = match prepare(list, at, flags, &old) {
				Ok(()) => {
					if search {
						musl::execvpe(path, argv, envp);
					} else {
						musl::execve(path, argv, envp);
					}
					util::errno()
				}
				Err(e) => e,
			};
			error.store(e, Relaxed);
			musl::_exit(127);
		}
		let mut r = if child < 0 { util::errno() } else { error.load(Relaxed) };
		if child > 0 && r != 0 {
			musl::waitpid(child as c_int, core::ptr::null_mut(), 0);
		} else if child > 0 && !pid.is_null() {
			*pid = child as c_int;
		}
		if child < 0 && r == 0 {
			r = EINVAL;
		}
		util::set_errno(before);
		musl::pthread_sigmask(SIG_SETMASK, old.as_ptr().cast(), core::ptr::null_mut());
		musl::munmap(page, PAGE);
		r
	}
}

fn ok(r: c_long) -> Result<c_int, c_int> {
	if r < 0 { Err(util::errno()) } else { Ok(r as c_int) }
}

/// Runs in the child: everything between fork and exec, in the order that
/// POSIX gives.
unsafe fn prepare(list: &[Action], at: *const Attr, flags: c_int, old: &[u64; 16]) -> Result<(), c_int> {
	const SIG_SETMASK: c_int = 2;
	const NSIG: c_int = 64;
	const SIG_IGN: usize = 1;
	let mut default = [0u64; 16];
	let mut mask = *old;
	// SAFETY: complete records and valid numbers; the pointers in the actions
	// are the parent's, copied with its memory.
	unsafe {
		if flags & SETSIGDEF != 0 {
			musl::posix_spawnattr_getsigdefault(at.cast(), default.as_mut_ptr().cast());
		}
		// A handler of the parent must not run here once signals are let in.
		for sig in 1..=NSIG {
			let mut a = [0usize; 32];
			let reset = default[0] >> (sig - 1) & 1 != 0;
			if musl::sigaction(sig, core::ptr::null(), a.as_mut_ptr().cast()) == 0 && (reset && a[0] != 0 || a[0] > SIG_IGN) {
				a = [0; 32];
				musl::sigaction(sig, a.as_ptr().cast(), core::ptr::null_mut());
			}
		}
		if flags & SETSID != 0 {
			ok(musl::setsid() as c_long)?;
		}
		if flags & SETPGROUP != 0 {
			let mut group = 0;
			musl::posix_spawnattr_getpgroup(at.cast(), &mut group);
			ok(musl::setpgid(0, group) as c_long)?;
		}
		if flags & SETSCHEDULER != 0 {
			ok(musl::syscall(abi::SYS_SCHED_SETSCHEDULER, 0 as c_int, (*at).policy, &raw const (*at).priority))?;
		} else if flags & SETSCHEDPARAM != 0 {
			ok(musl::syscall(abi::SYS_SCHED_SETPARAM, 0 as c_int, &raw const (*at).priority))?;
		}
		if flags & RESETIDS != 0 {
			ok(musl::syscall(abi::SYS_SETRESGID, -1 as c_int, musl::getgid(), -1 as c_int))?;
			ok(musl::syscall(abi::SYS_SETRESUID, -1 as c_int, musl::getuid(), -1 as c_int))?;
		}
		for a in list {
			run(a)?;
		}
		if flags & SETSIGMASK != 0 {
			musl::posix_spawnattr_getsigmask(at.cast(), mask.as_mut_ptr().cast());
		}
		musl::pthread_sigmask(SIG_SETMASK, mask.as_ptr().cast(), core::ptr::null_mut());
	}
	Ok(())
}

fn run(a: &Action) -> Result<(), c_int> {
	const F_GETFD: c_int = 1;
	const F_SETFD: c_int = 2;
	const FD_CLOEXEC: c_int = 1;
	// SAFETY: descriptors and valid paths; the kernel checks the numbers.
	unsafe {
		match a {
			// One that is not open is fine.
			Action::Close(fd) => {
				musl::close(*fd);
			}
			Action::Dup2(from, to) if from == to => {
				let old = ok(musl::fcntl(*from, F_GETFD) as c_long)?;
				ok(musl::fcntl(*from, F_SETFD, old & !FD_CLOEXEC) as c_long)?;
			}
			Action::Dup2(from, to) => {
				ok(musl::dup2(*from, *to) as c_long)?;
			}
			Action::Open(to, path, flags, mode) => {
				musl::close(*to);
				let fd = ok(musl::open(path.as_ptr(), *flags, *mode) as c_long)?;
				if fd != *to {
					ok(musl::dup2(fd, *to) as c_long)?;
					musl::close(fd);
				}
			}
			Action::Chdir(path) => {
				ok(musl::chdir(path.as_ptr()) as c_long)?;
			}
			Action::Fchdir(fd) => {
				ok(musl::fchdir(*fd) as c_long)?;
			}
			Action::CloseFrom(first) => crate::syscalls::closefrom(*first),
			Action::Foreground(fd) => {
				ok(musl::tcsetpgrp(*fd, musl::getpgid(0)) as c_long)?;
			}
		}
	}
	Ok(())
}

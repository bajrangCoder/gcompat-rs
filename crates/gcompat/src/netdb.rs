//! `getaddrinfo_a`: name lookups in the background.

use crate::util::Lock;
use crate::{abi, musl, util};
use abi::Timespec;
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_void};
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering::*};

const EINVAL: c_int = 22;
const EAI_AGAIN: c_int = -3;
const EAI_SYSTEM: c_int = -11;
const EAI_INPROGRESS: c_int = -100;
const EAI_NOTCANCELED: c_int = -102;
const EAI_ALLDONE: c_int = -103;
const EAI_INTR: c_int = -104;

/// `struct gaicb` from <netdb.h>.
#[repr(C)]
struct Request {
	name: *const c_char,
	service: *const c_char,
	hints: *const c_void,
	result: *mut c_void,
	state: AtomicI32,
	reserved: [c_int; 5],
}

/// `struct sigevent`; the last part is a union.
#[repr(C)]
#[derive(Clone, Copy)]
struct Sigevent {
	value: *mut c_void,
	signo: c_int,
	notify: c_int,
	function: Option<unsafe extern "C" fn(*mut c_void)>,
	attributes: *mut c_void,
	rest: [u64; 4],
}

abi::layout! {
	Request = "struct gaicb" { result = "ar_result" };
	Sigevent = "struct sigevent" { signo = "sigev_signo", notify = "sigev_notify", function = "sigev_notify_function" };
}

/// Counts finished lookups; waiters sleep on it.
static FINISHED: AtomicU32 = AtomicU32::new(0);
static NOTIFY: Lock = Lock::new();

/// One `getaddrinfo_a` call: when its last lookup ends, the program hears of it.
struct Batch {
	left: AtomicU32,
	event: Option<Sigevent>,
	pid: c_int,
	uid: u32,
}

struct Job {
	request: *mut Request,
	batch: *mut Batch,
}

unsafe extern "C" fn worker(job: *mut c_void) -> *mut c_void {
	// SAFETY: `job` was leaked for this thread. The program keeps the request
	// alive until it is done; the batch goes with its last job.
	unsafe {
		let job = Box::from_raw(job.cast::<Job>());
		let r = &*job.request;
		let mut res = core::ptr::null_mut();
		let code = musl::getaddrinfo(r.name, r.service, r.hints, &mut res);
		(*job.request).result = res;
		// The program may free the request as soon as it sees the new state.
		r.state.store(code, Release);
		FINISHED.fetch_add(1, Release);
		musl::syscall(abi::SYS_FUTEX, FINISHED.as_ptr(), 0x81 as c_int, c_int::MAX);
		if (*job.batch).left.fetch_sub(1, AcqRel) == 1 {
			let b = Box::from_raw(job.batch);
			if let Some(e) = b.event {
				let _one = NOTIFY.lock();
				notify(&e, b.pid, b.uid);
			}
		}
	}
	core::ptr::null_mut()
}

unsafe fn notify(e: &Sigevent, pid: c_int, uid: u32) {
	const SIGEV_SIGNAL: c_int = 0;
	const SIGEV_THREAD: c_int = 2;
	const SI_ASYNCNL: c_int = -60;
	#[repr(C)]
	struct Siginfo {
		signo: c_int,
		errno: c_int,
		code: c_int,
		pad: c_int,
		pid: c_int,
		uid: u32,
		value: *mut c_void,
		rest: [u64; 12],
	}
	const _: () = assert!(size_of::<Siginfo>() == 128);
	#[cfg(target_arch = "aarch64")]
	const SYS_RT_SIGQUEUEINFO: core::ffi::c_long = 138;
	#[cfg(target_arch = "x86_64")]
	const SYS_RT_SIGQUEUEINFO: core::ffi::c_long = 129;
	match (e.notify, e.function) {
		(SIGEV_SIGNAL, _) => {
			let i = Siginfo { signo: e.signo, errno: 0, code: SI_ASYNCNL, pad: 0, pid, uid, value: e.value, rest: [0; 12] };
			// SAFETY: a complete siginfo_t for our own process.
			unsafe { musl::syscall(SYS_RT_SIGQUEUEINFO, pid, e.signo, &raw const i) };
		}
		// This thread has nothing else to do, so it can be the one that glibc
		// would start. The requested attributes are not applied.
		// SAFETY: the program's function takes the value it supplied.
		(SIGEV_THREAD, Some(f)) => unsafe { f(e.value) },
		_ => {}
	}
}

/// Each lookup gets its own thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn getaddrinfo_a(mode: c_int, list: *const *mut Request, n: c_int, sev: *const Sigevent) -> c_int {
	const GAI_WAIT: c_int = 0;
	const GAI_NOWAIT: c_int = 1;
	if (mode != GAI_WAIT && mode != GAI_NOWAIT) || n < 0 {
		util::set_errno(EINVAL);
		return EAI_SYSTEM;
	}
	// SAFETY: `list` has `n` entries, each null or a valid request that the
	// program leaves alone until it is done.
	unsafe {
		let all: Vec<*mut Request> = (0..n as usize).map(|i| *list.add(i)).filter(|r| !r.is_null()).collect();
		let event = if mode == GAI_WAIT { None } else { sev.as_ref().copied() };
		let (pid, uid) = (musl::getpid(), musl::getuid());
		if all.is_empty() {
			if let Some(e) = event {
				notify(&e, pid, uid);
			}
			return 0;
		}
		let batch = Box::into_raw(Box::new(Batch { left: AtomicU32::new(all.len() as u32), event, pid, uid }));
		let mut failed = false;
		for &request in &all {
			(*request).state.store(EAI_INPROGRESS, Relaxed);
			(*request).result = core::ptr::null_mut();
			let job = Box::into_raw(Box::new(Job { request, batch }));
			let mut t = core::ptr::null_mut();
			if musl::pthread_create(&mut t, core::ptr::null(), worker, job.cast()) == 0 {
				musl::pthread_detach(t);
			} else {
				drop(Box::from_raw(job));
				(*request).state.store(EAI_AGAIN, Release);
				failed = true;
				if (*batch).left.fetch_sub(1, AcqRel) == 1 {
					drop(Box::from_raw(batch));
				}
			}
		}
		if mode == GAI_WAIT {
			for &r in &all {
				while (*r).state.load(Acquire) == EAI_INPROGRESS {
					sleep(|| (*r).state.load(Acquire) == EAI_INPROGRESS, None);
				}
			}
		}
		if failed { EAI_AGAIN } else { 0 }
	}
}

/// Sleeps until another lookup finishes, if `pending` still holds. False when
/// the time is up or a signal came.
fn sleep(pending: impl Fn() -> bool, left: Option<&Timespec>) -> bool {
	let seen = FINISHED.load(Acquire);
	if !pending() {
		return true;
	}
	let t = left.map_or(core::ptr::null(), |t| t as *const Timespec);
	const EAGAIN: c_int = 11;
	// SAFETY: a valid futex word and an optional relative time.
	unsafe { musl::syscall(abi::SYS_FUTEX, FINISHED.as_ptr(), 0x80 as c_int, seen, t) == 0 || util::errno() == EAGAIN }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn gai_error(r: *const Request) -> c_int {
	// SAFETY: the caller passes a valid request.
	unsafe { (*r).state.load(Acquire) }
}

/// Waits until at least one of the lookups is done.
#[unsafe(no_mangle)]
unsafe extern "C" fn gai_suspend(list: *const *const Request, n: c_int, timeout: *const Timespec) -> c_int {
	const ETIMEDOUT: c_int = 110;
	const NANOS: i64 = 1_000_000_000;
	// SAFETY: as for getaddrinfo_a; `timeout` is null or valid.
	unsafe {
		let all = || (0..n.max(0) as usize).map(|i| *list.add(i)).filter(|r| !r.is_null());
		if all().next().is_none() {
			return EAI_ALLDONE;
		}
		let pending = || all().all(|r| (*r).state.load(Acquire) == EAI_INPROGRESS);
		if !pending() {
			// Everything was finished before the call.
			let done = all().all(|r| (*r).state.load(Acquire) != EAI_INPROGRESS);
			return if done { EAI_ALLDONE } else { 0 };
		}
		let now = || {
			let mut t = Timespec { sec: 0, nsec: 0 };
			musl::clock_gettime(1, &mut t);
			t.sec * NANOS + t.nsec
		};
		let end = timeout.as_ref().map(|t| now().saturating_add(t.sec.saturating_mul(NANOS)).saturating_add(t.nsec));
		while pending() {
			let left = end.map(|e| {
				let d = (e - now()).max(0);
				Timespec { sec: d / NANOS, nsec: d % NANOS }
			});
			if left.is_some_and(|t| t.sec == 0 && t.nsec == 0) {
				return EAI_AGAIN;
			}
			if !sleep(pending, left.as_ref()) && util::errno() != ETIMEDOUT {
				return EAI_INTR;
			}
		}
	}
	0
}

/// A lookup that has its thread already runs to its end.
#[unsafe(no_mangle)]
unsafe extern "C" fn gai_cancel(r: *const Request) -> c_int {
	// SAFETY: the caller passes a valid request.
	let state = unsafe { (*r).state.load(Acquire) };
	if state == EAI_INPROGRESS { EAI_NOTCANCELED } else { EAI_ALLDONE }
}

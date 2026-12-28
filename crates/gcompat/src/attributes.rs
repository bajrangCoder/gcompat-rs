//! What glibc's thread attributes hold beyond musl's: processors and a signal
//! mask. A new thread applies them to itself before it runs the program's code.

use crate::abi::{self, PthreadAttr};
use crate::next::next;
use crate::util::bytes;
use crate::{musl, start, util};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_ulong, c_void};
use core::sync::atomic::{AtomicU32, Ordering::*};

const EINVAL: c_int = 22;
const ESRCH: c_int = 3;
const SIG_SETMASK: c_int = 2;
/// musl uses the first 40 bytes of its attribute and clears the rest.
const EXTRA: usize = 5;
/// musl's `_a_guardsize`.
const GUARD: usize = 1;
/// musl's `_a_stackaddr`: the upper end of the stack.
const STACK: usize = 2;
const _: () = assert!(size_of::<PthreadAttr>() >= (EXTRA + 1) * size_of::<usize>());

type Mask = [u64; 16];
type Start = unsafe extern "C" fn(*mut c_void) -> *mut c_void;

#[derive(Default, Clone)]
struct Extra {
	cpus: Vec<u8>,
	mask: Option<Mask>,
}

/// # Safety
/// `a` is an attribute that pthread_attr_init has set up.
unsafe fn extra<'a>(a: *const PthreadAttr) -> Option<&'a mut Extra> {
	// SAFETY: the word is null or was set by `make`.
	unsafe { (*a.cast::<*mut Extra>().add(EXTRA)).as_mut() }
}

/// # Safety
/// As above.
unsafe fn make<'a>(a: *mut PthreadAttr) -> &'a mut Extra {
	// SAFETY: as above; pthread_attr_destroy frees it.
	unsafe {
		let at = a.cast::<*mut Extra>().add(EXTRA);
		if (*at).is_null() {
			*at = Box::into_raw(Box::default());
		}
		&mut **at
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_destroy(a: *mut PthreadAttr) -> c_int {
	// SAFETY: passed on to the caller; the word is not used again.
	unsafe {
		let at = a.cast::<*mut Extra>().add(EXTRA);
		if !(*at).is_null() {
			drop(Box::from_raw(*at));
			*at = core::ptr::null_mut();
		}
		next!(pthread_attr_destroy: unsafe extern "C" fn(*mut PthreadAttr) -> c_int)(a)
	}
}

/// An empty set takes the processors out of the attribute again.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_setaffinity_np(a: *mut PthreadAttr, n: usize, set: *const u8) -> c_int {
	// SAFETY: `set` has `n` bytes unless it is null.
	unsafe {
		make(a).cpus = if set.is_null() || n == 0 { Vec::new() } else { core::slice::from_raw_parts(set, n).to_vec() };
	}
	0
}

/// Without processors in the attribute the answer is all of them.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_getaffinity_np(a: *const PthreadAttr, n: usize, set: *mut u8) -> c_int {
	// SAFETY: `set` has room for `n` bytes.
	unsafe {
		let Some(e) = extra(a).filter(|e| !e.cpus.is_empty()) else {
			set.write_bytes(0xff, n);
			return 0;
		};
		let fits = n.min(e.cpus.len());
		if e.cpus[fits..].iter().any(|b| *b != 0) {
			return EINVAL;
		}
		set.write_bytes(0, n);
		set.copy_from_nonoverlapping(e.cpus.as_ptr(), fits);
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_setsigmask_np(a: *mut PthreadAttr, mask: *const Mask) -> c_int {
	// SAFETY: `mask` is null or a signal set.
	unsafe { make(a).mask = mask.as_ref().copied() };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_getsigmask_np(a: *const PthreadAttr, mask: *mut Mask) -> c_int {
	const PTHREAD_ATTR_NO_SIGMASK_NP: c_int = -1;
	// SAFETY: `mask` is writable.
	unsafe {
		match extra(a).and_then(|e| e.mask) {
			Some(m) => {
				*mask = m;
				0
			}
			None => {
				*mask = [0; 16];
				PTHREAD_ATTR_NO_SIGMASK_NP
			}
		}
	}
}

/// The old way to name a stack: its upper end, with the size set apart.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_setstackaddr(a: *mut PthreadAttr, end: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { *a.cast::<usize>().add(STACK) = end };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_attr_getstackaddr(a: *const PthreadAttr, end: *mut usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { *end = *a.cast::<usize>().add(STACK) };
	0
}

const WAITING: u32 = u32::MAX;

struct Launch {
	start: Start,
	arg: *mut c_void,
	extra: Extra,
	/// The mask of the creating thread.
	inherited: Mask,
	/// `WAITING`, then 0 or the error.
	result: AtomicU32,
}

unsafe extern "C" fn launched(l: *mut c_void) -> *mut c_void {
	// SAFETY: the creator keeps the record until the result is there, and does
	// not touch it afterwards except to read the result, so everything else is
	// copied out first.
	unsafe {
		let l = &*l.cast::<Launch>();
		let (start, arg) = (l.start, l.arg);
		let mask = l.extra.mask.unwrap_or(l.inherited);
		let cpus = &l.extra.cpus;
		let e = if !cpus.is_empty() && musl::sched_setaffinity(0, cpus.len(), cpus.as_ptr().cast()) != 0 { util::errno() } else { 0 };
		let result = l.result.as_ptr();
		l.result.store(e as u32, Release);
		// The creator may be gone by now; waking an address does not touch it.
		musl::syscall(abi::SYS_FUTEX, result, 0x81 as c_int, 1);
		util::set_errno(0);
		if e != 0 {
			return core::ptr::null_mut();
		}
		musl::pthread_sigmask(SIG_SETMASK, mask.as_ptr().cast(), core::ptr::null_mut());
		start(arg)
	}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_create(t: *mut *mut c_void, a: *const PthreadAttr, start: Start, arg: *mut c_void) -> c_int {
	type Create = unsafe extern "C" fn(*mut *mut c_void, *const PthreadAttr, Start, *mut c_void) -> c_int;
	let create = next!(pthread_create: Create);
	// SAFETY: `a` is null or a valid attribute; the rest goes to musl. The copy
	// only shares what `extra` points to and is never destroyed.
	unsafe {
		// Without a guard the kernel merges musl's stacks with a mapping next to
		// them, which does not happen with glibc's. SELinux then takes that
		// mapping for a stack and forbids making it executable; the JVM, which
		// asks for no guard, cannot start on Android. musl rounds up to a page.
		let guarded;
		let a = if !a.is_null() && *a.cast::<usize>().add(GUARD) == 0 && *a.cast::<usize>().add(STACK) == 0 {
			let mut copy = a.read();
			*(&raw mut copy).cast::<usize>().add(GUARD) = 1;
			guarded = copy;
			&raw const guarded
		} else {
			a
		};
		let e = if a.is_null() { None } else { extra(a) };
		let Some(e) = e.filter(|e| !e.cpus.is_empty() || e.mask.is_some()) else { return create(t, a, start, arg) };
		// No signal may reach the thread before it has its mask.
		let (all, mut inherited): (Mask, Mask) = ([u64::MAX; 16], [0; 16]);
		musl::pthread_sigmask(SIG_SETMASK, all.as_ptr().cast(), inherited.as_mut_ptr().cast());
		let mut l = Launch { start, arg, extra: e.clone(), inherited, result: AtomicU32::new(WAITING) };
		let mut detached = 0;
		musl::pthread_attr_getdetachstate(a, &mut detached);
		let mut thread = core::ptr::null_mut();
		let mut r = create(&mut thread, a, launched, (&raw mut l).cast());
		if r == 0 {
			while l.result.load(Acquire) == WAITING {
				musl::syscall(abi::SYS_FUTEX, l.result.as_ptr(), 0x80 as c_int, WAITING, core::ptr::null::<c_void>());
			}
			r = l.result.load(Acquire) as c_int;
			if r == 0 {
				*t = thread;
			} else if detached == 0 {
				musl::pthread_join(thread, core::ptr::null_mut());
			}
		}
		musl::pthread_sigmask(SIG_SETMASK, inherited.as_ptr().cast(), core::ptr::null_mut());
		r
	}
}

/// musl reports only the part of the main thread's stack that is mapped so far,
/// at first about 130 KB. glibc reports what the soft limit allows. Runtimes
/// such as Dart's take the end of the stack from here.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_getattr_np(t: *mut c_void, a: *mut PthreadAttr) -> c_int {
	const RLIMIT_STACK: c_int = 3;
	const AT_PAGESZ: c_ulong = 6;
	const AT_EXECFN: c_ulong = 31;
	const UNLIMITED: u64 = 8 << 20;
	// SAFETY: `t` is a live thread and `a` is writable by contract. musl fills in
	// the size and the upper end.
	unsafe {
		let r = next!(pthread_getattr_np: unsafe extern "C" fn(*mut c_void, *mut PthreadAttr) -> c_int)(t, a);
		let words = a.cast::<usize>();
		let mut limit = [0u64; 2];
		if r != 0 || musl::getrlimit(RLIMIT_STACK, &mut limit) != 0 {
			return r;
		}
		let (size, end) = (*words, *words.add(STACK));
		// Another thread's stack never holds the arguments, not even in a child
		// that such a thread forked.
		if !(end.saturating_sub(size)..end).contains(&start::ARGUMENTS.load(Relaxed)) {
			return 0;
		}
		let limit = if limit[0] == u64::MAX { UNLIMITED } else { limit[0] } as usize;
		// The limit counts from the real end, above the strings of the arguments
		// and the environment. The program's file name is the last of them.
		let page = musl::getauxval(AT_PAGESZ) as usize;
		let last = musl::getauxval(AT_EXECFN) as usize;
		let above = match last.checked_sub(end) {
			Some(n) if n < limit / 2 => (n + bytes(last as *const c_char).len()) / page * page + page,
			_ => 0,
		};
		if limit > above {
			*words = (limit - above) & !(page - 1);
		}
		0
	}
}

/// musl refuses priority ceilings.
#[unsafe(no_mangle)]
extern "C" fn pthread_mutexattr_getprioceiling(_: *const c_void, _: *mut c_int) -> c_int {
	EINVAL
}
#[unsafe(no_mangle)]
extern "C" fn pthread_mutexattr_setprioceiling(_: *mut c_void, _: c_int) -> c_int {
	EINVAL
}

/// Sends a signal with a value, as sigqueue does, to one thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_sigqueue(t: *mut c_void, sig: c_int, value: *mut c_void) -> c_int {
	const SI_QUEUE: c_int = -1;
	// SAFETY: `t` is a live thread by contract; the record is complete.
	unsafe {
		let tid = crate::threads::pthread_gettid_np(t);
		if tid <= 0 {
			return ESRCH;
		}
		let (pid, before) = (musl::getpid(), util::errno());
		let i = abi::Siginfo::queued(sig, SI_QUEUE, pid, musl::getuid(), value);
		let r = musl::syscall(abi::SYS_RT_TGSIGQUEUEINFO, pid, tid, sig, &raw const i);
		let e = util::errno();
		util::set_errno(before);
		if r == 0 { 0 } else { e }
	}
}

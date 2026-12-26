//! pthread and semaphore additions.

use crate::next::next;
use crate::util::ThreadSlot;
use crate::{abi, musl, util};
use abi::{PthreadCond, PthreadMutex, Timespec};
use core::ffi::{c_int, c_void};
use core::sync::atomic::Ordering::Relaxed;

const EINVAL: c_int = 22;
const ENOTSUP: c_int = 95;
const ETIMEDOUT: c_int = 110;
const CLOCK_REALTIME: c_int = 0;
const CLOCK_MONOTONIC: c_int = 1;

// ---- Mutexes ----------------------------------------------------------------

/// A static initialiser such as PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP stores
/// the type where glibc keeps it. musl keeps it elsewhere and never uses that
/// word, so it would treat the mutex as a normal one and deadlock.
#[inline]
unsafe fn adopt(m: *mut PthreadMutex) {
	// SAFETY: the caller passes a valid mutex; the words are only ever accessed
	// atomically. Every thread that gets here writes the same value.
	unsafe {
		let m = &*m;
		let kind = m.glibc_kind().load(Relaxed);
		if kind != 0 && m.musl_type().load(Relaxed) == 0 {
			// 1 and 2 mean recursive and error-checking in both libraries;
			// 3 (adaptive) is a normal mutex that spins first.
			if kind == 1 || kind == 2 {
				m.musl_type().store(kind, Relaxed);
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_mutex_lock(m: *mut PthreadMutex) -> c_int {
	// SAFETY: the caller passes a valid mutex.
	unsafe {
		adopt(m);
		next!(pthread_mutex_lock: unsafe extern "C" fn(*mut PthreadMutex) -> c_int)(m)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_mutex_trylock(m: *mut PthreadMutex) -> c_int {
	// SAFETY: as above.
	unsafe {
		adopt(m);
		next!(pthread_mutex_trylock: unsafe extern "C" fn(*mut PthreadMutex) -> c_int)(m)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_mutex_timedlock(m: *mut PthreadMutex, t: *const Timespec) -> c_int {
	// SAFETY: as above, with a valid time.
	unsafe {
		adopt(m);
		next!(pthread_mutex_timedlock: unsafe extern "C" fn(*mut PthreadMutex, *const Timespec) -> c_int)(m, t)
	}
}

// ---- Waiting on a chosen clock ----------------------------------------------

fn now(clock: c_int) -> Timespec {
	let mut t = Timespec { sec: 0, nsec: 0 };
	// SAFETY: `t` is writable; only the two standard clocks are passed.
	unsafe { musl::clock_gettime(clock, &mut t) };
	t
}

fn passed(clock: c_int, t: &Timespec) -> bool {
	let n = now(clock);
	(n.sec, n.nsec) >= (t.sec, t.nsec)
}

/// The same moment on another clock.
fn convert(t: &Timespec, from: c_int, to: c_int) -> Timespec {
	const NANOS: i64 = 1_000_000_000;
	let (a, b) = (now(from), now(to));
	let mut sec = b.sec.saturating_add(t.sec.saturating_sub(a.sec));
	let mut nsec = b.nsec + t.nsec - a.nsec;
	while nsec < 0 {
		nsec += NANOS;
		sec = sec.saturating_sub(1);
	}
	while nsec >= NANOS {
		nsec -= NANOS;
		sec = sec.saturating_add(1);
	}
	Timespec { sec: sec.max(0), nsec }
}

fn clock_ok(c: c_int) -> bool {
	c == CLOCK_REALTIME || c == CLOCK_MONOTONIC
}

fn time_ok(t: &Timespec) -> bool {
	(0..1_000_000_000).contains(&t.nsec)
}

/// Repeats a wait that musl measures on `have` until the deadline on `want` has
/// really passed; the two drift apart when someone sets the system clock.
fn wait(want: c_int, have: c_int, t: &Timespec, mut f: impl FnMut(&Timespec) -> c_int) -> c_int {
	if want == have || !time_ok(t) {
		return f(t);
	}
	loop {
		match f(&convert(t, want, have)) {
			ETIMEDOUT if !passed(want, t) => continue,
			r => return r,
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_cond_clockwait(c: *mut PthreadCond, m: *mut PthreadMutex, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return EINVAL;
	}
	// SAFETY: the caller passes valid objects. Unlike the others this must not
	// wait twice: the mutex was released, so the predicate may have changed. An
	// early return is a spurious wakeup, which callers have to expect.
	unsafe {
		let own = (*c).musl_clock();
		if own == clock || !time_ok(&*t) {
			return musl::pthread_cond_timedwait(c, m, t);
		}
		match musl::pthread_cond_timedwait(c, m, &convert(&*t, clock, own)) {
			ETIMEDOUT if !passed(clock, &*t) => 0,
			r => r,
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_mutex_clocklock(m: *mut PthreadMutex, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return EINVAL;
	}
	// SAFETY: the caller passes a valid mutex and time.
	unsafe { wait(clock, CLOCK_REALTIME, &*t, |t| pthread_mutex_timedlock(m, t)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_rwlock_clockrdlock(l: *mut c_void, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return EINVAL;
	}
	// SAFETY: the caller passes a valid lock and time.
	unsafe { wait(clock, CLOCK_REALTIME, &*t, |t| musl::pthread_rwlock_timedrdlock(l, t)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_rwlock_clockwrlock(l: *mut c_void, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return EINVAL;
	}
	// SAFETY: as above.
	unsafe { wait(clock, CLOCK_REALTIME, &*t, |t| musl::pthread_rwlock_timedwrlock(l, t)) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sem_clockwait(s: *mut c_void, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return util::fail(EINVAL);
	}
	// SAFETY: the caller passes a valid semaphore and time.
	let r = unsafe { wait(clock, CLOCK_REALTIME, &*t, |t| if musl::sem_timedwait(s, t) == 0 { 0 } else { util::errno() }) };
	if r == 0 { 0 } else { util::fail(r) }
}

/// A null time waits for ever, as in glibc.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_clockjoin_np(th: *mut c_void, ret: *mut *mut c_void, clock: c_int, t: *const Timespec) -> c_int {
	if !clock_ok(clock) {
		return EINVAL;
	}
	// SAFETY: the caller passes a joinable thread; `t` is null or valid.
	unsafe {
		match t.as_ref() {
			None => musl::pthread_join(th, ret),
			Some(t) => wait(clock, CLOCK_REALTIME, t, |t| musl::pthread_timedjoin_np(th, ret, t)),
		}
	}
}

// ---- Read-write lock kinds --------------------------------------------------

/// musl's locks have no writer preference. glibc treats kinds 0 and 1 alike, as
/// reader preference; kind 2, which really prefers writers, is refused.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_rwlockattr_setkind_np(a: *mut c_int, kind: c_int) -> c_int {
	match kind {
		0 | 1 => {
			// SAFETY: the attribute has two ints in both libraries; musl uses
			// the first and leaves the second alone.
			unsafe { *a.add(1) = kind };
			0
		}
		2 => ENOTSUP,
		_ => EINVAL,
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_rwlockattr_getkind_np(a: *const c_int, kind: *mut c_int) -> c_int {
	// SAFETY: as above; pthread_rwlockattr_init has cleared both.
	unsafe { *kind = *a.add(1) };
	0
}

// ---- Cancellation cleanup ---------------------------------------------------
//
// In C, glibc's pthread_cleanup_push saves the registers with __sigsetjmp in an
// on-stack buffer and registers it. When the thread ends, the library jumps
// back there; the program runs the handler and calls __pthread_unwind_next.

/// `__pthread_unwind_buf_t`: a saved register set, then four spare pointers.
#[repr(C)]
struct UnwindBuf {
	regs: abi::JmpRegs,
	mask_saved: c_int,
	spare: [*mut c_void; 4],
}

/// What the thread passed to pthread_exit, plus one so that zero means that it
/// was cancelled instead.
static EXIT_VALUE: ThreadSlot = ThreadSlot::new(None);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_exit(v: *mut c_void) -> ! {
	EXIT_VALUE.set((v as usize).wrapping_add(1) as *mut c_void);
	unwind_frames();
	end_thread()
}

/// `struct _Unwind_Exception` of the C++ ABI, with room for the larger one of
/// 32-bit ARM. Nobody looks at the class; zero means "not a C++ exception".
#[repr(C)]
struct Exception {
	class: u64,
	cleanup: Option<unsafe extern "C" fn(c_int, *mut c_void)>,
	private: [u64; 14],
}

/// Destroys the objects in the frames of this thread and runs the handlers of
/// `pthread_cleanup_push`, which C++ and `-fexceptions` code leaves to the
/// unwinder. Ends the thread at the outermost frame that has unwind information;
/// returns only in a program without libgcc.
fn unwind_frames() {
	type Stop = unsafe extern "C" fn(c_int, c_int, u64, *mut c_void, *mut c_void, *mut c_void) -> c_int;
	type Unwind = unsafe extern "C" fn(*mut Exception, Stop, *mut c_void) -> c_int;
	unsafe extern "C" fn next_frame(_: c_int, actions: c_int, _: u64, _: *mut c_void, _: *mut c_void, _: *mut c_void) -> c_int {
		const END_OF_STACK: c_int = 16;
		if actions & END_OF_STACK != 0 {
			// Once a handler has run, the unwinder cannot return to us.
			end_thread()
		}
		0
	}
	unsafe extern "C" fn caught(_: c_int, _: *mut c_void) {
		util::fatal(format_args!("gcompat-rs: a catch (...) block kept pthread_exit from ending the thread"));
	}
	/// The record must outlive this frame: handlers run on the stack above it.
	static RECORD: ThreadSlot = ThreadSlot::new(Some(musl::free));
	// SAFETY: the symbol has this type in every libgcc and libunwind, and the
	// frames that the call leaves are never returned to. malloc aligns to 16 on
	// the 64-bit targets and to 8, which the ABI asks for, on 32-bit ARM.
	unsafe {
		let f = musl::dlsym(core::ptr::null_mut(), c"_Unwind_ForcedUnwind".as_ptr());
		let e = musl::malloc(size_of::<Exception>()).cast::<Exception>();
		if !f.is_null() && !e.is_null() {
			e.write(Exception { class: 0, cleanup: Some(caught), private: [0; 14] });
			RECORD.set(e.cast());
			core::mem::transmute::<*mut c_void, Unwind>(f)(e, next_frame, core::ptr::null_mut());
		}
	}
}

unsafe extern "C" fn jump_back(buf: *mut c_void) {
	// SAFETY: `buf` was filled by __sigsetjmp in a frame that is still live:
	// leaving that frame unregisters it.
	unsafe { musl::longjmp(buf, 1) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_register_cancel(buf: *mut UnwindBuf) {
	// SAFETY: musl's cleanup record is three pointers and fits the spare space,
	// which glibc reserves for the library.
	unsafe { musl::_pthread_cleanup_push((&raw mut (*buf).spare).cast(), Some(jump_back), buf.cast()) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_unregister_cancel(buf: *mut UnwindBuf) {
	// SAFETY: undoes the call above; zero means "do not run it".
	unsafe { musl::_pthread_cleanup_pop((&raw mut (*buf).spare).cast(), 0) }
}

/// The two below also make cancellation wait for a cancellation point in between.
/// The word behind musl's record keeps the old type.
#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_register_cancel_defer(buf: *mut UnwindBuf) {
	const DEFERRED: c_int = 0;
	let mut old = 0;
	// SAFETY: as in __pthread_register_cancel.
	unsafe {
		musl::pthread_setcanceltype(DEFERRED, &mut old);
		(*buf).spare[3] = old as usize as *mut c_void;
		__pthread_register_cancel(buf);
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_unregister_cancel_restore(buf: *mut UnwindBuf) {
	// SAFETY: undoes the call above.
	unsafe {
		__pthread_unregister_cancel(buf);
		musl::pthread_setcanceltype((*buf).spare[3] as usize as c_int, core::ptr::null_mut());
	}
}

/// `struct __pthread_cleanup_frame`, which old C++ headers put on the stack with
/// this function as its destructor.
#[repr(C)]
struct Frame {
	routine: unsafe extern "C" fn(*mut c_void),
	arg: *mut c_void,
	run: c_int,
	kind: c_int,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_cleanup_routine(f: *mut Frame) {
	// SAFETY: the program filled in the frame.
	unsafe {
		if (*f).run != 0 {
			((*f).routine)((*f).arg)
		}
	}
}

/// Go on ending the thread after one handler has run.
#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_unwind_next(_: *mut UnwindBuf) -> ! {
	end_thread()
}

/// Runs the registered handlers that are left and ends the thread with the
/// value that pthread_exit was given.
fn end_thread() -> ! {
	const CANCELED: usize = usize::MAX;
	let v = EXIT_VALUE.get() as usize;
	let v = if v == 0 { CANCELED } else { v - 1 };
	// SAFETY: as in pthread_exit. musl has already taken the finished handler
	// off its list, so this runs the next one.
	unsafe { next!(pthread_exit: unsafe extern "C" fn(*mut c_void) -> !)(v as *mut c_void) }
}

/// The kernel's number of a thread. musl does not hand it out, but the clock
/// number of a thread contains it: the inverted thread ID above three flag bits.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_gettid_np(t: *mut c_void) -> c_int {
	let mut clock = 0;
	// SAFETY: `t` is a live thread by contract and `clock` is writable.
	if unsafe { musl::pthread_getcpuclockid(t, &mut clock) } == 0 { !(clock >> 3) } else { -1 }
}

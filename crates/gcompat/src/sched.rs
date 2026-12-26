//! Scheduler calls. musl's versions always fail with ENOSYS, because POSIX
//! means processes where Linux means threads. glibc passes them on.

use crate::{abi, musl};
use core::ffi::{c_int, c_void};

macro_rules! direct {
	($($name:ident($($a:ident: $t:ty),*) = $n:ident;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t),*) -> c_int {
			// SAFETY: the kernel checks the pointers and fails with EFAULT.
			unsafe { musl::syscall(abi::$n, $($a),*) as c_int }
		}
	)*};
}

direct! {
	sched_getparam(pid: c_int, p: *mut c_void) = SYS_SCHED_GETPARAM;
	sched_setparam(pid: c_int, p: *const c_void) = SYS_SCHED_SETPARAM;
	sched_getscheduler(pid: c_int) = SYS_SCHED_GETSCHEDULER;
	sched_setscheduler(pid: c_int, policy: c_int, p: *const c_void) = SYS_SCHED_SETSCHEDULER;
	sched_getattr(pid: c_int, a: *mut c_void, size: u32, flags: u32) = SYS_SCHED_GETATTR;
	sched_setattr(pid: c_int, a: *mut c_void, flags: u32) = SYS_SCHED_SETATTR;
}

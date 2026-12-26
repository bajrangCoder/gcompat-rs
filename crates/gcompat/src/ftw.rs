//! `ftw` and `nftw`: glibc counts the entry types from 0, musl from 1.

use crate::caller::{is_glibc, with_caller};
use crate::next::next;
use crate::util::{self, ThreadSlot};
use core::ffi::{c_char, c_int, c_void};

type Visit = unsafe extern "C" fn(*const c_char, *const c_void, c_int, *mut c_void) -> c_int;

/// The program's callback for the walk this thread is in; musl passes on no
/// argument of ours.
static CALLBACK: ThreadSlot = ThreadSlot::new(None);

unsafe extern "C" fn shifted(path: *const c_char, st: *const c_void, kind: c_int, at: *mut c_void) -> c_int {
	// SAFETY: set by `walk` for the duration of the walk. For ftw the fourth
	// argument is absent and the program's callback does not look at it.
	unsafe {
		let f = core::mem::transmute::<*mut c_void, Visit>(CALLBACK.get());
		f(path, st, kind - 1, at)
	}
}

fn walk(f: Visit, run: impl FnOnce() -> c_int) -> c_int {
	// A callback may start a walk of its own.
	let outer = CALLBACK.get();
	CALLBACK.set(f as *mut c_void);
	let r = run();
	CALLBACK.set(outer);
	r
}

unsafe extern "C" fn nftw_for(path: *const c_char, f: Visit, fds: c_int, flags: c_int, caller: usize) -> c_int {
	const FTW_ACTIONRETVAL: c_int = 16;
	const EINVAL: c_int = 22;
	let nftw = next!(nftw: unsafe extern "C" fn(*const c_char, Visit, c_int, c_int) -> c_int);
	// SAFETY: passed on to the caller.
	unsafe {
		if !is_glibc(caller) {
			return nftw(path, f, fds, flags);
		}
		// musl cannot skip a subtree, and it would take the request for "stop".
		if flags & FTW_ACTIONRETVAL != 0 {
			return util::fail(EINVAL);
		}
		walk(f, || nftw(path, shifted, fds, flags))
	}
}
with_caller!(nftw, 4, crate::ftw::nftw_for);

unsafe extern "C" fn ftw_for(path: *const c_char, f: Visit, fds: c_int, caller: usize) -> c_int {
	let ftw = next!(ftw: unsafe extern "C" fn(*const c_char, Visit, c_int) -> c_int);
	// SAFETY: passed on to the caller.
	unsafe { if is_glibc(caller) { walk(f, || ftw(path, shifted, fds)) } else { ftw(path, f, fds) } }
}
with_caller!(ftw, 3, crate::ftw::ftw_for);

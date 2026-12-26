//! C++ ABI hooks that libstdc++ expects from libc.

use crate::musl;
use crate::util::ThreadSlot;
use core::ffi::{c_int, c_void};

type Dtor = unsafe extern "C" fn(*mut c_void);

struct Node {
	run: Dtor,
	object: *mut c_void,
	next: *mut Node,
}

static LIST: ThreadSlot = ThreadSlot::new(Some(at_thread_exit));

/// Registers the destructor of a `thread_local` object of this thread.
#[unsafe(no_mangle)]
unsafe extern "C" fn __cxa_thread_atexit_impl(run: Dtor, object: *mut c_void, _dso: *mut c_void) -> c_int {
	// SAFETY: a fresh block of the right size, initialised before use.
	unsafe {
		let n = musl::malloc(size_of::<Node>()).cast::<Node>();
		if n.is_null() {
			return -1;
		}
		n.write(Node { run, object, next: LIST.get().cast() });
		LIST.set(n.cast());
	}
	0
}

unsafe extern "C" fn at_thread_exit(list: *mut c_void) {
	LIST.set(list);
	run_thread_destructors();
}

/// Newest first. A destructor may register further ones, so look again.
pub fn run_thread_destructors() {
	loop {
		let n = LIST.get().cast::<Node>();
		if n.is_null() {
			return;
		}
		// SAFETY: nodes come from `__cxa_thread_atexit_impl`, belong to this
		// thread, and are unlinked before their destructor runs.
		unsafe {
			let node = n.read();
			LIST.set(node.next.cast());
			musl::free(n.cast());
			(node.run)(node.object);
		}
	}
}

//! Reaching musl's version of a function that this library replaces.
//!
//! Inside this library a plain call to such a function binds to our own
//! version, so `next!` looks the name up behind us in the loader's order.

use crate::musl;
use core::ffi::{CStr, c_void};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;
const RTLD_DEFAULT: *mut c_void = core::ptr::null_mut();

/// `next!(name: fn type)`: musl's `name`, looked up once.
macro_rules! next {
	($name:ident : $ty:ty) => {{
		static AT: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
		const NAME: &core::ffi::CStr = match core::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()) {
			Ok(n) => n,
			Err(_) => panic!("bad name"),
		};
		// SAFETY: `find` returns the address of musl's function of that name,
		// whose C signature the caller states as `$ty`.
		#[allow(unused_unsafe)]
		unsafe {
			core::mem::transmute::<usize, $ty>(crate::next::find(&AT, NAME))
		}
	}};
}
pub(crate) use next;

#[inline]
pub fn find(cache: &AtomicUsize, name: &CStr) -> usize {
	match cache.load(Relaxed) {
		0 => look_up(cache, name),
		p => p,
	}
}

#[cold]
fn look_up(cache: &AtomicUsize, name: &CStr) -> usize {
	let errno = crate::util::errno();
	// SAFETY: a valid C string and the two special handles.
	let p = unsafe {
		// In a musl process that loaded us late, musl's libc comes earlier in
		// the order, so there is nothing behind us and the default finds it.
		match musl::dlsym(RTLD_NEXT, name.as_ptr()) as usize {
			0 => musl::dlsym(RTLD_DEFAULT, name.as_ptr()) as usize,
			p => p,
		}
	};
	if p == 0 {
		crate::util::fatal(format_args!("gcompat-rs: musl has no {name:?}"));
	}
	crate::util::set_errno(errno);
	cache.store(p, Relaxed);
	p
}

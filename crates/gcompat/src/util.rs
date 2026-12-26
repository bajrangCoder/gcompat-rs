//! Small helpers shared by all modules.

use crate::musl;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::sync::atomic::{AtomicU32, Ordering};

pub fn errno() -> c_int {
	// SAFETY: musl returns the calling thread's valid errno address.
	unsafe { *musl::__errno_location() }
}

pub fn set_errno(e: c_int) {
	// SAFETY: as above.
	unsafe { *musl::__errno_location() = e }
}

/// Set errno and return -1, the usual way for a C function to fail.
pub fn fail<T: From<i8>>(e: c_int) -> T {
	set_errno(e);
	T::from(-1)
}

pub fn abort() -> ! {
	// SAFETY: takes no arguments and does not return.
	unsafe { musl::abort() }
}

/// Unbuffered standard error, for messages just before the process ends.
pub struct Stderr;

impl core::fmt::Write for Stderr {
	fn write_str(&mut self, s: &str) -> core::fmt::Result {
		// SAFETY: a valid buffer; a failed write is of no further interest.
		unsafe { musl::write(2, s.as_ptr().cast(), s.len()) };
		Ok(())
	}
}

pub fn fatal(why: core::fmt::Arguments) -> ! {
	use core::fmt::Write;
	let _ = writeln!(Stderr, "{why}");
	abort()
}

/// The bytes of a C string without its terminator.
///
/// # Safety
/// `s` must point to a C string that outlives the result.
pub unsafe fn bytes<'a>(s: *const c_char) -> &'a [u8] {
	// SAFETY: passed on to the caller.
	unsafe { CStr::from_ptr(s) }.to_bytes()
}

/// A lock for rare, short critical sections. Sleeps on a futex.
pub struct Lock(AtomicU32);

pub struct Guard<'a>(&'a Lock);

impl Lock {
	pub const fn new() -> Lock {
		Lock(AtomicU32::new(0))
	}
	pub fn lock(&self) -> Guard<'_> {
		if self.0.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {
			while self.0.swap(2, Ordering::Acquire) != 0 {
				futex(&self.0, 0x80, 2);
			}
		}
		Guard(self)
	}
}

impl Drop for Guard<'_> {
	fn drop(&mut self) {
		if self.0.0.swap(0, Ordering::Release) == 2 {
			futex(&self.0.0, 0x81, 1);
		}
	}
}

fn futex(at: &AtomicU32, op: c_int, val: u32) {
	let e = errno();
	// SAFETY: a valid, aligned futex word; no timeout is passed.
	unsafe { musl::syscall(crate::abi::SYS_FUTEX, at.as_ptr(), op, val, core::ptr::null::<c_void>()) };
	set_errno(e);
}

/// A lazily created pthread key: one pointer per thread, with a destructor.
pub struct ThreadSlot {
	key: AtomicU32,
	destroy: Option<unsafe extern "C" fn(*mut c_void)>,
}

impl ThreadSlot {
	pub const fn new(destroy: Option<unsafe extern "C" fn(*mut c_void)>) -> ThreadSlot {
		ThreadSlot { key: AtomicU32::new(0), destroy }
	}
	fn key(&self) -> u32 {
		// Stored plus one, so that zero means "not created yet".
		let k = self.key.load(Ordering::Acquire);
		if k != 0 {
			return k - 1;
		}
		let mut new = 0;
		// SAFETY: `new` is writable; the destructor matches the C signature.
		if unsafe { musl::pthread_key_create(&mut new, self.destroy) } != 0 {
			fatal(format_args!("gcompat-rs: out of thread keys"));
		}
		match self.key.compare_exchange(0, new + 1, Ordering::AcqRel, Ordering::Acquire) {
			Ok(_) => new,
			Err(k) => {
				// SAFETY: we created this key just now and nobody has seen it.
				unsafe { musl::pthread_key_delete(new) };
				k - 1
			}
		}
	}
	pub fn get(&self) -> *mut c_void {
		// SAFETY: `key` returns a live key.
		unsafe { musl::pthread_getspecific(self.key()) }
	}
	pub fn set(&self, v: *mut c_void) {
		// SAFETY: as above.
		if unsafe { musl::pthread_setspecific(self.key(), v) } != 0 {
			fatal(format_args!("gcompat-rs: out of memory for thread data"));
		}
	}
}

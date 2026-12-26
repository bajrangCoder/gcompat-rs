//! The `_r` forms of functions that musl only has with a static result.

use crate::musl;
use crate::util::{Lock, bytes};
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::sync::atomic::{AtomicPtr, Ordering::Relaxed};

const ENOENT: c_int = 2;
const EIO: c_int = 5;
const ERANGE: c_int = 34;

/// Hands out pieces of the caller's buffer.
pub struct Arena {
	pub at: *mut u8,
	pub left: usize,
}

impl Arena {
	pub fn take(&mut self, n: usize, align: usize) -> Option<*mut u8> {
		let pad = (self.at as usize).wrapping_neg() & (align - 1);
		if self.left < pad + n {
			return None;
		}
		// SAFETY: just checked to lie inside the buffer.
		unsafe {
			let p = self.at.add(pad);
			self.at = p.add(n);
			self.left -= pad + n;
			Some(p)
		}
	}
	/// A copy of a C string; null stays null.
	pub unsafe fn string(&mut self, s: *const c_char) -> Option<*mut c_char> {
		if s.is_null() {
			return Some(core::ptr::null_mut());
		}
		// SAFETY: `s` is a C string; the copy includes its terminator.
		unsafe {
			let n = bytes(s).len() + 1;
			let p = self.take(n, 1)?;
			core::ptr::copy_nonoverlapping(s.cast(), p, n);
			Some(p.cast())
		}
	}
	/// A copy of a null-terminated list of C strings.
	pub unsafe fn list(&mut self, l: *const *mut c_char) -> Option<*mut *mut c_char> {
		// SAFETY: as described.
		unsafe {
			let mut n = 0;
			while !l.is_null() && !(*l.add(n)).is_null() {
				n += 1;
			}
			let p = self.take((n + 1) * size_of::<usize>(), align_of::<usize>())?.cast::<*mut c_char>();
			for i in 0..n {
				*p.add(i) = self.string(*l.add(i))?;
			}
			*p.add(n) = core::ptr::null_mut();
			Some(p)
		}
	}
}

/// A record whose strings can move into a caller's buffer.
pub trait Record: Copy {
	unsafe fn store(&self, a: &mut Arena) -> Option<Self>;
}

macro_rules! record {
	($n:ident = $c:literal { $($f:ident: $t:tt),* }) => {
		#[repr(C)]
		#[derive(Clone, Copy)]
		pub struct $n { $(pub $f: $crate::reentrant::record!(@type $t)),* }
		crate::abi::layout! { $n = $c {}; }
		impl $crate::reentrant::Record for $n {
			unsafe fn store(&self, a: &mut $crate::reentrant::Arena) -> Option<$n> {
				// SAFETY: the fields come from musl and are valid strings.
				unsafe { Some($n { $($f: $crate::reentrant::record!(@copy a, self.$f, $t)),* }) }
			}
		}
	};
	(@type str) => { *mut core::ffi::c_char };
	(@type list) => { *mut *mut core::ffi::c_char };
	(@type $t:tt) => { $t };
	(@copy $a:ident, $v:expr, str) => { $a.string($v)? };
	(@copy $a:ident, $v:expr, list) => { $a.list($v)? };
	(@copy $a:ident, $v:expr, $t:tt) => { $v };
}

pub(crate) use record;

type Long = core::ffi::c_long;
record!(Passwd = "struct passwd" { name: str, passwd: str, uid: u32, gid: u32, gecos: str, dir: str, shell: str });
record!(Group = "struct group" { name: str, passwd: str, gid: u32, mem: list });
record!(Spwd = "struct spwd" { name: str, pwdp: str, lstchg: Long, min: Long, max: Long, warn: Long, inact: Long, expire: Long, flag: Long });
record!(Protoent = "struct protoent" { name: str, aliases: list, proto: c_int });

/// The four trailing arguments every `_r` function has.
pub struct Out<T> {
	pub record: *mut T,
	pub buf: *mut c_char,
	pub len: usize,
	pub result: *mut *mut T,
}

impl<T: Record> Out<T> {
	/// Copies the record out; false when the buffer is too small.
	pub unsafe fn put(&self, r: &T) -> bool {
		let mut a = Arena { at: self.buf.cast(), left: self.len };
		// SAFETY: the caller of the `_r` function passed valid memory.
		unsafe {
			match r.store(&mut a) {
				Some(v) => {
					*self.record = v;
					*self.result = self.record;
					true
				}
				None => false,
			}
		}
	}
	pub unsafe fn none(&self) {
		// SAFETY: as above.
		unsafe { *self.result = core::ptr::null_mut() }
	}
}

/// The next record of a database that musl walks with a static result. One that
/// did not fit is kept, so that the caller can retry with a larger buffer.
unsafe fn walk<T: Record>(next: unsafe extern "C" fn() -> *mut c_void, kept: &AtomicPtr<T>, lock: &Lock, out: Out<T>) -> c_int {
	let _g = lock.lock();
	// SAFETY: musl's result stays valid until the next call, which the lock
	// keeps from happening here.
	unsafe {
		out.none();
		let mut r = kept.swap(core::ptr::null_mut(), Relaxed);
		if r.is_null() {
			r = next().cast();
		}
		if r.is_null() {
			return ENOENT;
		}
		if out.put(&*r) {
			return 0;
		}
		kept.store(r, Relaxed);
		ERANGE
	}
}

macro_rules! walkers {
	($($name:ident = $next:path => $t:ty;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t) -> c_int {
			static KEPT: AtomicPtr<$t> = AtomicPtr::new(core::ptr::null_mut());
			static LOCK: Lock = Lock::new();
			// SAFETY: passed on to the caller.
			unsafe { walk($next, &KEPT, &LOCK, Out { record, buf, len, result }) }
		}
	)*};
}

walkers! {
	getpwent_r = musl::getpwent => Passwd;
	getgrent_r = musl::getgrent => Group;
	getprotoent_r = musl::getprotoent => Protoent;
}

macro_rules! from_file {
	($($name:ident = $next:path => $t:ty;)*) => {$(
		/// On a small buffer the file goes back to where it was.
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name(f: *mut c_void, record: *mut $t, buf: *mut c_char, len: usize, result: *mut *mut $t) -> c_int {
			static LOCK: Lock = Lock::new();
			let _g = LOCK.lock();
			let out = Out { record, buf, len, result };
			// SAFETY: passed on to the caller.
			unsafe {
				out.none();
				let at = musl::ftello(f);
				let r = $next(f).cast::<$t>();
				if r.is_null() {
					return ENOENT;
				}
				if out.put(&*r) {
					return 0;
				}
				if musl::fseeko(f, at, 0) == 0 { ERANGE } else { EIO }
			}
		}
	)*};
}

from_file! {
	fgetpwent_r = musl::fgetpwent => Passwd;
	fgetgrent_r = musl::fgetgrent => Group;
	fgetspent_r = musl::fgetspent => Spwd;
}

static PROTO: Lock = Lock::new();

#[unsafe(no_mangle)]
unsafe extern "C" fn getprotobyname_r(
	name: *const c_char,
	record: *mut Protoent,
	buf: *mut c_char,
	len: usize,
	result: *mut *mut Protoent,
) -> c_int {
	let _g = PROTO.lock();
	// SAFETY: passed on to the caller. Not found is success with a null result.
	unsafe { found(musl::getprotobyname(name), Out { record, buf, len, result }) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn getprotobynumber_r(
	n: c_int,
	record: *mut Protoent,
	buf: *mut c_char,
	len: usize,
	result: *mut *mut Protoent,
) -> c_int {
	let _g = PROTO.lock();
	// SAFETY: as above.
	unsafe { found(musl::getprotobynumber(n), Out { record, buf, len, result }) }
}

unsafe fn found(r: *mut c_void, out: Out<Protoent>) -> c_int {
	let r = r.cast::<Protoent>();
	// SAFETY: `r` is null or musl's static record, protected by a lock.
	unsafe {
		out.none();
		if r.is_null() || out.put(&*r) { 0 } else { ERANGE }
	}
}

macro_rules! utmp {
	($($name:ident($($a:ident: $t:ty),*) = $f:ident;)*) => {$(
		/// musl keeps no login records, so there is never an entry.
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $name($($a: $t,)* record: *mut c_void, result: *mut *mut c_void) -> c_int {
			// SAFETY: both results are writable; musl's record has glibc's size.
			unsafe {
				let r = musl::$f($($a),*);
				if r.is_null() {
					*result = core::ptr::null_mut();
					return -1;
				}
				core::ptr::copy_nonoverlapping(r.cast::<u8>(), record.cast(), UTMP);
				*result = record;
			}
			0
		}
	)*};
}
const UTMP: usize = crate::abi::measured("size struct utmpx");

utmp! {
	getutent_r() = getutxent;
	getutid_r(id: *const c_void) = getutxid;
	getutline_r(line: *const c_void) = getutxline;
}

/// Walks a `tsearch` tree and passes an argument along.
#[unsafe(no_mangle)]
unsafe extern "C" fn twalk_r(root: *const c_void, f: unsafe extern "C" fn(*const c_void, c_uint, *mut c_void), arg: *mut c_void) {
	#[derive(Clone, Copy)]
	struct Ctx {
		f: unsafe extern "C" fn(*const c_void, c_uint, *mut c_void),
		arg: *mut c_void,
	}
	static CURRENT: crate::util::ThreadSlot = crate::util::ThreadSlot::new(None);
	unsafe extern "C" fn visit(node: *const c_void, order: c_uint, _depth: c_int) {
		// SAFETY: set for the duration of the walk below.
		unsafe {
			let c = *CURRENT.get().cast::<Ctx>();
			(c.f)(node, order, c.arg)
		}
	}
	let mut c = Ctx { f, arg };
	let outer = CURRENT.get();
	CURRENT.set((&raw mut c).cast());
	// SAFETY: `root` is null or a tree node.
	unsafe { musl::twalk(root, visit) };
	CURRENT.set(outer);
}

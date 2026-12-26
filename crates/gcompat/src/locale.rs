//! `locale_t` objects that programs can look into.
//!
//! glibc's <ctype.h> reads the character tables straight from the object
//! (`isalpha_l` is a macro, and libstdc++ copies the pointers). musl's object
//! ends before that point, so such code would read stray memory. Ours starts
//! with musl's fields and continues with glibc's.

use crate::musl;
use crate::next::next;
use core::ffi::{c_char, c_int, c_void};

/// Slots before the tables; musl uses the first six.
const CATEGORIES: usize = 13;
const MUSL_SLOTS: usize = 6;

/// `struct __locale_struct`
#[repr(C)]
struct Locale {
	slots: [*const c_void; CATEGORIES],
	ctype_b: *const u16,
	ctype_tolower: *const i32,
	ctype_toupper: *const i32,
	names: [*const c_char; CATEGORIES],
}

crate::abi::layout! {
	Locale = "struct __locale_struct" { ctype_b = "__ctype_b", names = "__names" };
}

type Musl = *mut [*const c_void; MUSL_SLOTS];

/// Moves an object made by musl into one of ours.
unsafe fn widen(m: Musl) -> *mut Locale {
	if m.is_null() {
		return core::ptr::null_mut();
	}
	// SAFETY: `m` is a live musl locale; freelocale accepts its static ones too.
	unsafe {
		let l = musl::malloc(size_of::<Locale>()).cast::<Locale>();
		if !l.is_null() {
			let mut slots = [core::ptr::null(); CATEGORIES];
			slots[..MUSL_SLOTS].copy_from_slice(&*m);
			l.write(Locale {
				slots,
				ctype_b: *musl::__ctype_b_loc(),
				ctype_tolower: *musl::__ctype_tolower_loc(),
				ctype_toupper: *musl::__ctype_toupper_loc(),
				names: [c"C.UTF-8".as_ptr(); CATEGORIES],
			});
		}
		next!(freelocale: unsafe extern "C" fn(Musl))(m);
		l
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn newlocale(mask: c_int, name: *const c_char, base: *mut Locale) -> *mut Locale {
	// SAFETY: passed on to the caller. A given object starts with musl's fields;
	// musl changes them in place and returns the same pointer.
	unsafe {
		let m = next!(newlocale: unsafe extern "C" fn(c_int, *const c_char, *mut Locale) -> Musl)(mask, name, base);
		if !base.is_null() && m.cast() == base { base } else { widen(m) }
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn duplocale(l: *mut Locale) -> *mut Locale {
	// SAFETY: `l` is one of ours or LC_GLOBAL_LOCALE, which musl handles.
	unsafe { widen(next!(duplocale: unsafe extern "C" fn(*mut Locale) -> Musl)(l)) }
}

/// Every object a program holds came from `widen`.
#[unsafe(no_mangle)]
unsafe extern "C" fn freelocale(l: *mut Locale) {
	// SAFETY: allocated in `widen`.
	unsafe { musl::free(l.cast()) }
}

// musl exports these too, and they would lead past the versions above.

#[unsafe(no_mangle)]
unsafe extern "C" fn __newlocale(mask: c_int, name: *const c_char, base: *mut Locale) -> *mut Locale {
	// SAFETY: passed on to the caller.
	unsafe { newlocale(mask, name, base) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __duplocale(l: *mut Locale) -> *mut Locale {
	// SAFETY: passed on to the caller.
	unsafe { duplocale(l) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __freelocale(l: *mut Locale) {
	// SAFETY: passed on to the caller.
	unsafe { freelocale(l) }
}

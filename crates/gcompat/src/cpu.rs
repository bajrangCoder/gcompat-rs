//! Two symbols of libgcc_s. A libgcc_s built for glibc refers to its own
//! `__cpu_model` and `__cpu_indicator_init` under a version that is not the
//! default one. musl does not consider such definitions, so the library would not
//! load. These take their place, and the function runs the real one, which then
//! fills in our `__cpu_model`.

use crate::dl::{LinkMap, link_map};
use core::ffi::{CStr, c_int, c_uint};

/// Vendor, type, subtype and features; zero until the function has run.
#[unsafe(no_mangle)]
static mut __cpu_model: [c_uint; 4] = [0; 4];

/// Finds a definition in one object, whatever its version.
///
/// # Safety
/// `map` must be an entry of the loader's list.
unsafe fn definition(map: &LinkMap, name: &CStr) -> Option<usize> {
	const DT_STRTAB: usize = 5;
	const DT_SYMTAB: usize = 6;
	const DT_GNU_HASH: usize = 0x6fff_fef5;
	#[repr(C)]
	struct Symbol {
		name: u32,
		info: u8,
		other: u8,
		section: u16,
		value: usize,
		size: usize,
	}
	// SAFETY: the tables of a loaded object have the layout of the ELF
	// specification; a chain ends at an odd hash.
	unsafe {
		let names = map.tag(DT_STRTAB)? as *const i8;
		let table = map.tag(DT_SYMTAB)? as *const Symbol;
		let hash = map.tag(DT_GNU_HASH)? as *const u32;
		let (buckets, first, words) = (*hash, *hash.add(1), *hash.add(2));
		if buckets == 0 {
			return None;
		}
		let start = hash.add(4 + 2 * words as usize);
		let want = name.to_bytes().iter().fold(5381u32, |h, c| h.wrapping_mul(33).wrapping_add(*c as u32));
		let mut i = *start.add((want % buckets) as usize);
		if i < first {
			return None;
		}
		loop {
			let h = *start.add((buckets + i - first) as usize);
			let s = &*table.add(i as usize);
			if h | 1 == want | 1 && s.section != 0 && CStr::from_ptr(names.add(s.name as usize)) == name {
				return Some(map.addr + s.value);
			}
			if h & 1 != 0 {
				return None;
			}
			i += 1;
		}
	}
}

/// Returns 0, or -1 when no library brings the real one.
#[unsafe(no_mangle)]
extern "C" fn __cpu_indicator_init() -> c_int {
	let ours = __cpu_indicator_init as *const () as usize;
	let mut real = None;
	// SAFETY: `link_map` passes entries of the list. The function found has this
	// type in every version of libgcc, and only fills in the model.
	unsafe {
		link_map(|m| {
			real = definition(m, c"__cpu_indicator_init").filter(|at| *at != ours);
			real.is_some()
		});
		match real {
			Some(f) => core::mem::transmute::<usize, extern "C" fn() -> c_int>(f)(),
			None => -1,
		}
	}
}

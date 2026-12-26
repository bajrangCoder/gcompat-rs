//! Rust's allocator on top of the process's `malloc`.
//!
//! Memory that C code is meant to `free` must come from `malloc` directly, not
//! from a `Vec` or `Box`.

use crate::musl;
use core::alloc::{GlobalAlloc, Layout};

struct Malloc;

#[global_allocator]
static HEAP: Malloc = Malloc;

const MALLOC_ALIGN: usize = 2 * size_of::<usize>();

// SAFETY: malloc and posix_memalign return blocks of the requested size and
// alignment or null, and free accepts both kinds.
unsafe impl GlobalAlloc for Malloc {
	unsafe fn alloc(&self, l: Layout) -> *mut u8 {
		// SAFETY: the layout's alignment is a power of two; it is only passed on
		// when it is at least the pointer size.
		unsafe {
			if l.align() <= MALLOC_ALIGN {
				return musl::malloc(l.size()).cast();
			}
			let mut p = core::ptr::null_mut();
			if musl::posix_memalign(&mut p, l.align(), l.size()) == 0 { p.cast() } else { core::ptr::null_mut() }
		}
	}
	unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
		// SAFETY: `p` came from `alloc`.
		unsafe { musl::free(p.cast()) }
	}
	unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
		// SAFETY: `p` came from `alloc` with layout `l`.
		unsafe {
			if l.align() <= MALLOC_ALIGN {
				return musl::realloc(p.cast(), new).cast();
			}
			let q = self.alloc(Layout::from_size_align_unchecked(new, l.align()));
			if !q.is_null() {
				core::ptr::copy_nonoverlapping(p, q, l.size().min(new));
				self.dealloc(p, l);
			}
			q
		}
	}
}

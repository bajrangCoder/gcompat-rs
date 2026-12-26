//! Obstacks: stacks of objects in a chain of chunks. The macros in <obstack.h>
//! work on the struct directly and call in here when a chunk is full.

use crate::musl;
use core::ffi::{VaList, c_char, c_int, c_long, c_uint, c_void};

#[repr(C)]
pub struct Chunk {
	limit: *mut u8,
	prev: *mut Chunk,
}

type Alloc = *const c_void;

#[repr(C)]
pub struct Obstack {
	chunk_size: c_long,
	chunk: *mut Chunk,
	object_base: *mut u8,
	next_free: *mut u8,
	chunk_limit: *mut u8,
	temp: *mut c_void,
	alignment_mask: c_int,
	chunkfun: Alloc,
	freefun: Alloc,
	extra_arg: *mut c_void,
	flags: c_uint,
}

const USE_EXTRA_ARG: c_uint = 1;
const MAYBE_EMPTY: c_uint = 2;
const ALLOC_FAILED: c_uint = 4;

crate::abi::layout! {
	Obstack = "struct obstack" { object_base = "object_base", alignment_mask = "alignment_mask", extra_arg = "extra_arg" };
}

#[unsafe(no_mangle)]
static mut obstack_exit_failure: c_int = 1;

#[unsafe(no_mangle)]
static mut obstack_alloc_failed_handler: unsafe extern "C" fn() = out_of_memory;

unsafe extern "C" fn out_of_memory() {
	// SAFETY: plain output; the variable is the program's to set beforehand.
	unsafe {
		musl::fputs(c"memory exhausted\n".as_ptr(), musl::stderr);
		crate::start::exit(obstack_exit_failure)
	}
}

impl Obstack {
	unsafe fn new_chunk(&self, size: c_long) -> *mut Chunk {
		// SAFETY: the flag says which signature the program's function has.
		unsafe {
			if self.flags & USE_EXTRA_ARG != 0 {
				let f: unsafe extern "C" fn(*mut c_void, c_long) -> *mut Chunk = core::mem::transmute(self.chunkfun);
				f(self.extra_arg, size)
			} else {
				let f: unsafe extern "C" fn(c_long) -> *mut Chunk = core::mem::transmute(self.chunkfun);
				f(size)
			}
		}
	}
	unsafe fn drop_chunk(&self, c: *mut Chunk) {
		// SAFETY: as above.
		unsafe {
			if self.flags & USE_EXTRA_ARG != 0 {
				let f: unsafe extern "C" fn(*mut c_void, *mut Chunk) = core::mem::transmute(self.freefun);
				f(self.extra_arg, c)
			} else {
				let f: unsafe extern "C" fn(*mut Chunk) = core::mem::transmute(self.freefun);
				f(c)
			}
		}
	}
	/// First aligned byte behind a chunk's header.
	unsafe fn contents(&self, c: *mut Chunk) -> *mut u8 {
		let mask = self.alignment_mask as usize;
		// SAFETY: chunks are larger than header plus alignment.
		unsafe {
			let p = c.cast::<u8>().add(size_of::<Chunk>());
			p.add((p as usize).wrapping_neg() & mask)
		}
	}
	/// Make `c`, of `size` bytes, the current chunk.
	unsafe fn install(&mut self, c: *mut Chunk, size: c_long) {
		// SAFETY: the block is `size` bytes long and ours.
		unsafe {
			let end = c.cast::<u8>().add(size as usize);
			c.write(Chunk { limit: end, prev: self.chunk });
			self.chunk = c;
			self.chunk_limit = end;
		}
	}
}

unsafe fn begin(o: *mut Obstack, size: c_long, align: c_long, new: Alloc, free: Alloc, extra: Option<*mut c_void>) -> c_int {
	// One page less what malloc needs for itself.
	const DEFAULT_SIZE: c_long = 4096 - 32;
	const DEFAULT_ALIGN: c_long = 16;
	let align = if align == 0 { DEFAULT_ALIGN } else { align };
	// SAFETY: `o` is writable and gets every field.
	unsafe {
		o.write(Obstack {
			chunk_size: if size == 0 { DEFAULT_SIZE } else { size },
			chunk: core::ptr::null_mut(),
			object_base: core::ptr::null_mut(),
			next_free: core::ptr::null_mut(),
			chunk_limit: core::ptr::null_mut(),
			temp: core::ptr::null_mut(),
			alignment_mask: (align - 1) as c_int,
			chunkfun: new,
			freefun: free,
			extra_arg: extra.unwrap_or(core::ptr::null_mut()),
			flags: if extra.is_some() { USE_EXTRA_ARG } else { 0 },
		});
		let o = &mut *o;
		let c = o.new_chunk(o.chunk_size);
		if c.is_null() {
			o.flags |= ALLOC_FAILED;
			obstack_alloc_failed_handler();
			return 0;
		}
		o.install(c, o.chunk_size);
		o.object_base = o.contents(c);
		o.next_free = o.object_base;
	}
	1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _obstack_begin(o: *mut Obstack, size: c_int, align: c_int, new: Alloc, free: Alloc) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { begin(o, size.into(), align.into(), new, free, None) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _obstack_begin_1(o: *mut Obstack, size: c_int, align: c_int, new: Alloc, free: Alloc, arg: *mut c_void) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { begin(o, size.into(), align.into(), new, free, Some(arg)) }
}

/// Moves the growing object to a new chunk with room for `length` more bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _obstack_newchunk(o: *mut Obstack, length: c_int) {
	// SAFETY: `o` was set up by _obstack_begin; the object lies in its chunk.
	unsafe {
		let o = &mut *o;
		let old = o.chunk;
		let have = o.next_free as usize - o.object_base as usize;
		let want = have as c_long + length as c_long + (have >> 3) as c_long + o.alignment_mask as c_long + 100;
		let size = want.max(o.chunk_size);
		let c = o.new_chunk(size);
		if c.is_null() {
			o.flags |= ALLOC_FAILED;
			return obstack_alloc_failed_handler();
		}
		o.install(c, size);
		let base = o.contents(c);
		core::ptr::copy_nonoverlapping(o.object_base, base, have);
		// The old chunk held nothing but this object: it can go.
		if o.flags & MAYBE_EMPTY == 0 && o.object_base == o.contents(old) {
			(*c).prev = (*old).prev;
			o.drop_chunk(old);
		}
		o.object_base = base;
		o.next_free = base.add(have);
		o.flags &= !MAYBE_EMPTY;
	}
}

unsafe fn holds(c: *mut Chunk, p: *mut u8) -> bool {
	// SAFETY: `c` is a live chunk.
	unsafe { (c as usize) < p as usize && p as usize <= (*c).limit as usize }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _obstack_allocated_p(o: *mut Obstack, p: *mut c_void) -> c_int {
	// SAFETY: walks the chain of live chunks.
	unsafe {
		let mut c = (*o).chunk;
		while !c.is_null() && !holds(c, p.cast()) {
			c = (*c).prev;
		}
		!c.is_null() as c_int
	}
}

/// Frees `p` and everything younger; null frees all.
#[unsafe(no_mangle)]
unsafe extern "C" fn obstack_free(o: *mut Obstack, p: *mut c_void) {
	// SAFETY: walks the chain and frees each chunk once.
	unsafe {
		let o = &mut *o;
		let mut c = o.chunk;
		while !c.is_null() && !holds(c, p.cast()) {
			let prev = (*c).prev;
			o.drop_chunk(c);
			c = prev;
			o.flags |= MAYBE_EMPTY;
		}
		if !c.is_null() {
			o.object_base = p.cast();
			o.next_free = p.cast();
			o.chunk_limit = (*c).limit;
			o.chunk = c;
		} else if !p.is_null() {
			crate::util::fatal(format_args!("obstack_free: object is not in this obstack"));
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn _obstack_memory_used(o: *mut Obstack) -> c_int {
	let mut n = 0;
	// SAFETY: walks the chain of live chunks.
	unsafe {
		let mut c = (*o).chunk;
		while !c.is_null() {
			n += (*c).limit as usize - c as usize;
			c = (*c).prev;
		}
	}
	n as c_int
}

/// Appends formatted text to the growing object, without a terminator.
pub unsafe fn vprintf(o: *mut Obstack, f: *const c_char, ap: VaList) -> c_int {
	// SAFETY: asprintf's result is ours until freed; the object grows only
	// after the chunk has room.
	unsafe {
		let mut s = core::ptr::null_mut();
		let n = crate::printf::vasprintf(&mut s, f, ap);
		if n < 0 {
			return n;
		}
		if ((*o).chunk_limit as usize - (*o).next_free as usize) < n as usize {
			_obstack_newchunk(o, n);
		}
		core::ptr::copy_nonoverlapping(s.cast(), (*o).next_free, n as usize);
		(*o).next_free = (*o).next_free.add(n as usize);
		musl::free(s.cast());
		n
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn obstack_vprintf(o: *mut Obstack, f: *const c_char, ap: VaList) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { vprintf(o, f, ap) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn obstack_printf(o: *mut Obstack, f: *const c_char, ap: ...) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { vprintf(o, f, ap) }
}

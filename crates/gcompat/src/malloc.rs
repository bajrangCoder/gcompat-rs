//! `malloc` statistics and tuning.
//!
//! musl's allocator keeps no public counters. What can be known from outside is
//! how much memory the kernel gave the process, so the fields that would need
//! the allocator's own books stay zero; symbols.toml says so.

use crate::musl;
use core::ffi::{c_int, c_void};

/// `struct mallinfo2`; `struct mallinfo` has the same fields as int.
#[repr(C)]
#[derive(Default)]
struct Mallinfo2 {
	arena: usize,
	ordblks: usize,
	smblks: usize,
	hblks: usize,
	hblkhd: usize,
	usmblks: usize,
	fsmblks: usize,
	uordblks: usize,
	fordblks: usize,
	keepcost: usize,
}

crate::abi::layout! {
	Mallinfo2 = "struct mallinfo2" {};
}

/// Private writable memory without a file, in bytes: heap, thread stacks and
/// anonymous mappings. `VmData` in /proc/self/status.
fn data_size() -> usize {
	let mut text = [0u8; 4096];
	// SAFETY: the buffer is passed with its size.
	let n = unsafe {
		let fd = musl::open(c"/proc/self/status".as_ptr(), 0o2000000);
		if fd < 0 {
			return 0;
		}
		let n = musl::read(fd, text.as_mut_ptr().cast(), text.len());
		musl::close(fd);
		n.max(0) as usize
	};
	let kb = text[..n]
		.split(|&c| c == b'\n')
		.find_map(|l| l.strip_prefix(b"VmData:"))
		.map(|v| v.iter().filter(|c| c.is_ascii_digit()).fold(0usize, |a, c| a * 10 + (c - b'0') as usize));
	kb.unwrap_or(0) * 1024
}

/// `struct mallinfo`: ten ints. The total wraps beyond 2 GB, as in glibc.
#[repr(C)]
struct Mallinfo {
	arena: c_int,
	rest: [c_int; 9],
}

#[unsafe(no_mangle)]
extern "C" fn mallinfo2() -> Mallinfo2 {
	Mallinfo2 { arena: data_size(), ..Default::default() }
}

#[unsafe(no_mangle)]
extern "C" fn mallinfo() -> Mallinfo {
	Mallinfo { arena: data_size() as c_int, rest: [0; 9] }
}

/// Reports whether memory went back to the system. musl returns memory by
/// itself and has no call for it, so the honest answer is no.
#[unsafe(no_mangle)]
extern "C" fn malloc_trim(_pad: usize) -> c_int {
	0
}

/// Zero means that the parameter was not accepted.
#[unsafe(no_mangle)]
extern "C" fn mallopt(_param: c_int, _value: c_int) -> c_int {
	0
}

/// Page-aligned memory, rounded up to whole pages.
#[unsafe(no_mangle)]
unsafe extern "C" fn pvalloc(n: usize) -> *mut c_void {
	// SAFETY: plain allocation; the page size is a power of two.
	unsafe {
		let page = musl::getpagesize() as usize;
		match n.checked_next_multiple_of(page) {
			Some(n) => musl::memalign(page, n.max(page)),
			None => {
				crate::util::set_errno(12);
				core::ptr::null_mut()
			}
		}
	}
}

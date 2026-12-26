//! `ld-linux-*.so.1`: the program interpreter that glibc executables name.
//!
//! The kernel maps the program and this file, then jumps to `_start`. We map
//! musl's own loader into the same process, point the auxiliary vector at it,
//! add our library to `LD_PRELOAD` and jump to musl. No second `execve` takes
//! place, so `/proc/self/exe`, `argv` and `/proc/self/cmdline` stay correct.
//!
//! The file is also an ordinary shared object. aarch64 glibc libraries list
//! `ld-linux-aarch64.so.1` as a dependency, so a musl process that loads one
//! pulls this file in, and its own dependency brings in the compat library.
//!
//! Nothing here may use a libc: when `_start` runs there is none.
#![no_std]

mod arch;
mod start;

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
	arch::die(b"gcompat-rs loader: internal error\n")
}

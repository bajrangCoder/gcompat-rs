//! Terminal speeds.
//!
//! Up to glibc 2.41 a `speed_t` was a constant such as B9600 = 015, as in musl.
//! From 2.42 on it is the rate itself, B9600 = 9600, any rate may be set, and
//! input and output differ if the program wants that. glibc has two versions of
//! each function; musl's loader knows one, so these look at the caller.

use crate::caller::{needs, with_caller};
use crate::next::next;
use crate::{abi, musl, util};
use core::ffi::{c_int, c_ulong};

const EINVAL: c_int = 22;
const CBAUD: u32 = 0o10017;
/// "The rate is in c_ospeed."
const BOTHER: u32 = 0o10000;
const INPUT: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
	flags: [u32; 4],
	line: u8,
	cc: [u8; 32],
	ispeed: u32,
	ospeed: u32,
}
const CFLAG: usize = 2;
abi::layout! { Termios = "struct termios" { line = "c_line", cc = "c_cc" }; }

/// The kernel's `struct termios2`.
#[repr(C)]
struct Kernel {
	flags: [u32; 4],
	line: u8,
	cc: [u8; 19],
	ispeed: u32,
	ospeed: u32,
}
const TCGETS2: c_int = 0x802c_542a_u32 as c_int;
const TCSETS2: c_int = 0x402c_542b;

const LOW: [u32; 16] = [0, 50, 75, 110, 134, 150, 200, 300, 600, 1200, 1800, 2400, 4800, 9600, 19200, 38400];
const HIGH: [u32; 15] =
	[57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000, 4000000];

/// The constant for a rate; `BOTHER` when there is none.
fn code(rate: u32) -> u32 {
	if let Some(i) = LOW.iter().position(|r| *r == rate) {
		return i as u32;
	}
	HIGH.iter().position(|r| *r == rate).map_or(BOTHER, |i| 0o10001 + i as u32)
}

impl Termios {
	fn set_output(&mut self, r: u32) {
		self.flags[CFLAG] = self.flags[CFLAG] & !CBAUD | code(r);
		self.ospeed = r;
	}
	/// Zero means "the same as for output" to the kernel.
	fn set_input(&mut self, r: u32) {
		self.flags[CFLAG] = self.flags[CFLAG] & !(CBAUD << INPUT) | code(r) << INPUT;
		self.ispeed = r;
	}
}

fn rates(caller: usize) -> bool {
	needs(caller, c"GLIBC_2.42")
}

/// Each pair sets the same fields: one takes a rate whoever calls, the other
/// passes the constants of older callers on to musl.
macro_rules! set {
	($($new:ident $old:ident $imp:ident, $($f:ident)*;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $new(t: *mut Termios, rate: u32) -> c_int {
			// SAFETY: the caller passes a valid record.
			unsafe { $((*t).$f(rate);)* }
			0
		}
		with_caller!($old, 2, $imp);
		unsafe extern "C" fn $imp(t: *mut Termios, speed: u32, caller: usize) -> c_int {
			// SAFETY: as above.
			unsafe {
				if rates(caller) {
					return $new(t, speed);
				}
				next!($old: unsafe extern "C" fn(*mut Termios, u32) -> c_int)(t, speed)
			}
		}
	)*};
}
set! {
	cfsetobaud cfsetospeed set_ospeed, set_output;
	cfsetibaud cfsetispeed set_ispeed, set_input;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cfsetbaud(t: *mut Termios, rate: u32) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe { cfsetobaud(t, rate) | cfsetibaud(t, rate) }
}

with_caller!(cfsetspeed, 2, set_speed);
/// Took rates as well as constants before glibc 2.42 too.
unsafe extern "C" fn set_speed(t: *mut Termios, speed: u32, caller: usize) -> c_int {
	// SAFETY: passed on to the caller.
	unsafe {
		if rates(caller) {
			return cfsetbaud(t, speed);
		}
		let speed = if speed > 15 && code(speed) != BOTHER { code(speed) } else { speed };
		next!(cfsetspeed: unsafe extern "C" fn(*mut Termios, u32) -> c_int)(t, speed)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cfgetobaud(t: *const Termios) -> u32 {
	// SAFETY: the caller passes a valid record.
	unsafe { (*t).ospeed }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cfgetibaud(t: *const Termios) -> u32 {
	// SAFETY: the caller passes a valid record.
	unsafe { (*t).ispeed }
}

with_caller!(cfgetospeed, 1, get_output);
with_caller!(cfgetispeed, 1, get_input);

unsafe extern "C" fn get_output(t: *const Termios, caller: usize) -> u32 {
	// SAFETY: the caller passes a valid record.
	let t = unsafe { &*t };
	if rates(caller) { t.ospeed } else { t.flags[CFLAG] & CBAUD }
}

unsafe extern "C" fn get_input(t: *const Termios, caller: usize) -> u32 {
	// SAFETY: the caller passes a valid record.
	let t = unsafe { &*t };
	if rates(caller) { t.ispeed } else { t.flags[CFLAG] & CBAUD }
}

with_caller!(tcgetattr, 2, get_attributes);
/// Fills in the speeds as well, which musl leaves alone.
unsafe extern "C" fn get_attributes(fd: c_int, t: *mut Termios, caller: usize) -> c_int {
	// SAFETY: the kernel fills in the record; the caller's one is writable.
	unsafe {
		if rates(caller) {
			let mut k = core::mem::MaybeUninit::<Kernel>::uninit();
			if musl::ioctl(fd, TCGETS2, k.as_mut_ptr()) != 0 {
				return -1;
			}
			let k = k.assume_init();
			let mut cc = [0; 32];
			cc[..19].copy_from_slice(&k.cc);
			*t = Termios { flags: k.flags, line: k.line, cc, ispeed: k.ispeed, ospeed: k.ospeed };
			return 0;
		}
		let r = next!(tcgetattr: unsafe extern "C" fn(c_int, *mut Termios) -> c_int)(fd, t);
		if r == 0 {
			let speed = (*t).flags[CFLAG] & CBAUD;
			(*t).ispeed = speed;
			(*t).ospeed = speed;
		}
		r
	}
}

with_caller!(tcsetattr, 3, set_attributes);
unsafe extern "C" fn set_attributes(fd: c_int, when: c_int, t: *const Termios, caller: usize) -> c_int {
	// SAFETY: the caller passes a valid record.
	unsafe {
		if !rates(caller) {
			return next!(tcsetattr: unsafe extern "C" fn(c_int, c_int, *const Termios) -> c_int)(fd, when, t);
		}
		if !(0..=2).contains(&when) {
			return util::fail(EINVAL);
		}
		let t = &*t;
		let mut cc = [0; 19];
		cc.copy_from_slice(&t.cc[..19]);
		let k = Kernel { flags: t.flags, line: t.line, cc, ispeed: t.ispeed, ospeed: t.ospeed };
		musl::ioctl(fd, TCSETS2 + when, &raw const k)
	}
}

const _: () = assert!(size_of::<Kernel>() == (TCSETS2 as c_ulong >> 16 & 0x3fff) as usize);

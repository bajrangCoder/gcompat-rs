//! `arc4random` and the reentrant forms of `random` and `drand48`.

use crate::{musl, util};
use core::ffi::{c_char, c_int, c_long, c_uint, c_void};

const EINVAL: c_int = 22;

// ---- arc4random -------------------------------------------------------------

/// Straight from the kernel, as glibc does. Cannot fail: without randomness the
/// process must not go on.
#[unsafe(no_mangle)]
unsafe extern "C" fn arc4random_buf(buf: *mut c_void, n: usize) {
	const EINTR: c_int = 4;
	let saved = util::errno();
	let mut done = 0;
	while done < n {
		// SAFETY: the rest of the buffer is writable.
		let r = unsafe { musl::getrandom(buf.cast::<u8>().add(done).cast(), n - done, 0) };
		match r {
			1.. => done += r as usize,
			_ if util::errno() == EINTR => {}
			_ => return from_device(buf.cast(), n),
		}
	}
	util::set_errno(saved);
}

/// For kernels, or sandboxes, without getrandom.
#[cold]
fn from_device(buf: *mut u8, n: usize) {
	// SAFETY: `buf` has `n` writable bytes.
	unsafe {
		let fd = musl::open(c"/dev/urandom".as_ptr(), 0o2000000);
		let mut done = 0;
		while done < n {
			let r = musl::read(fd, buf.add(done).cast(), n - done);
			if r <= 0 {
				util::fatal(format_args!("arc4random: no source of randomness"));
			}
			done += r as usize;
		}
		musl::close(fd);
	}
}

#[unsafe(no_mangle)]
pub extern "C" fn arc4random() -> u32 {
	let mut v = 0u32;
	// SAFETY: four writable bytes.
	unsafe { arc4random_buf((&raw mut v).cast(), 4) };
	v
}

/// Uniform below `bound`: draws that would favour small values are repeated.
#[unsafe(no_mangle)]
pub extern "C" fn arc4random_uniform(bound: u32) -> u32 {
	if bound < 2 {
		return 0;
	}
	let skip = bound.wrapping_neg() % bound;
	loop {
		let v = arc4random();
		if v >= skip {
			return v % bound;
		}
	}
}

// ---- random_r ---------------------------------------------------------------
//
// The additive feedback generator that BSD introduced with random(3):
// x[i] = x[i - degree] + x[i - separation], result x[i] >> 1. The state is
// seeded with the "minimal standard" generator x = 16807 x mod (2^31 - 1).

/// `struct random_data` from <stdlib.h>.
#[repr(C)]
pub struct RandomData {
	front: *mut i32,
	rear: *mut i32,
	state: *mut i32,
	kind: c_int,
	degree: c_int,
	separation: c_int,
	end: *mut i32,
}

/// Degree, separation and the state size in bytes that selects each type. One
/// extra word in front of the state records the type and position.
const TYPES: [(usize, usize, usize); 5] = [(0, 0, 8), (7, 3, 32), (15, 1, 64), (31, 3, 128), (63, 1, 256)];

impl RandomData {
	/// Remember the position in the word in front of the state.
	unsafe fn save(&self) {
		// SAFETY: a set-up state has that word.
		unsafe {
			let at = if self.kind == 0 { 0 } else { self.rear.offset_from(self.state) as c_int };
			*self.state.sub(1) = at * 5 + self.kind;
		}
	}
	unsafe fn next(&mut self) -> i32 {
		// SAFETY: the pointers stay between `state` and `end`.
		unsafe {
			if self.kind == 0 {
				let v = ((*self.state as u32).wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff) as i32;
				*self.state = v;
				return v;
			}
			let v = (*self.front as u32).wrapping_add(*self.rear as u32);
			*self.front = v as i32;
			for p in [&mut self.front, &mut self.rear] {
				*p = p.add(1);
				if *p >= self.end {
					*p = self.state;
				}
			}
			(v >> 1) as i32
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn random_r(d: *mut RandomData, out: *mut i32) -> c_int {
	// SAFETY: both are valid or null, and `d` was set up by initstate_r.
	unsafe {
		if d.is_null() || out.is_null() || (*d).state.is_null() {
			return util::fail(EINVAL);
		}
		*out = (*d).next();
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn srandom_r(seed: c_uint, d: *mut RandomData) -> c_int {
	// SAFETY: `d` was set up by initstate_r, so `state` has `degree` words.
	unsafe {
		if d.is_null() || (*d).state.is_null() || !(0..5).contains(&(*d).kind) {
			return util::fail(EINVAL);
		}
		let d = &mut *d;
		let mut x = if seed == 0 { 1 } else { seed as i32 as i64 };
		*d.state = x as i32;
		if d.kind == 0 {
			return 0;
		}
		for i in 1..d.degree as usize {
			x = 16807 * x % 0x7fff_ffff;
			if x < 0 {
				x += 0x7fff_ffff;
			}
			*d.state.add(i) = x as i32;
		}
		d.front = d.state.add(d.separation as usize);
		d.rear = d.state;
		for _ in 0..d.degree * 10 {
			d.next();
		}
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn initstate_r(seed: c_uint, buf: *mut c_char, n: usize, d: *mut RandomData) -> c_int {
	if d.is_null() || n < TYPES[0].2 {
		return util::fail(EINVAL);
	}
	let kind = TYPES.iter().rposition(|t| n >= t.2).unwrap_or(0);
	// SAFETY: `buf` has `n` bytes, enough for the word in front and the state;
	// a previous state, if any, is still valid.
	unsafe {
		let d = &mut *d;
		if !d.state.is_null() {
			d.save();
		}
		let (degree, separation, _) = TYPES[kind];
		d.kind = kind as c_int;
		d.degree = degree as c_int;
		d.separation = separation as c_int;
		d.state = buf.cast::<i32>().add(1);
		d.end = d.state.add(degree);
		srandom_r(seed, d);
		d.save();
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn setstate_r(buf: *mut c_char, d: *mut RandomData) -> c_int {
	if buf.is_null() || d.is_null() {
		return util::fail(EINVAL);
	}
	// SAFETY: `buf` is a state that initstate_r filled in.
	unsafe {
		let d = &mut *d;
		let word = *buf.cast::<i32>();
		let (kind, at) = (word % 5, (word / 5) as usize);
		let Some(&(degree, separation, _)) = usize::try_from(kind).ok().and_then(|k| TYPES.get(k)) else {
			return util::fail(EINVAL);
		};
		if at > degree || word < 0 {
			return util::fail(EINVAL);
		}
		if !d.state.is_null() {
			d.save();
		}
		d.kind = kind;
		d.degree = degree as c_int;
		d.separation = separation as c_int;
		d.state = buf.cast::<i32>().add(1);
		d.end = d.state.add(degree);
		if kind != 0 {
			d.rear = d.state.add(at);
			d.front = d.state.add((at + separation) % degree);
		}
	}
	0
}

// ---- drand48_r --------------------------------------------------------------

/// `struct drand48_data` from <stdlib.h>.
#[repr(C)]
pub struct Drand48Data {
	x: [u16; 3],
	old: [u16; 3],
	c: u16,
	init: u16,
	a: u64,
}

crate::abi::layout! {
	RandomData = "struct random_data" {};
	Drand48Data = "struct drand48_data" {};
}

impl Drand48Data {
	fn step(&mut self, x: &mut [u16; 3]) -> u64 {
		if self.init == 0 {
			self.a = 0x5_deec_e66d;
			self.c = 0xb;
			self.init = 1;
		}
		let v = x[0] as u64 | (x[1] as u64) << 16 | (x[2] as u64) << 32;
		let v = v.wrapping_mul(self.a).wrapping_add(self.c as u64) & 0xffff_ffff_ffff;
		*x = [v as u16, (v >> 16) as u16, (v >> 32) as u16];
		v
	}
}

fn as_double(v: u64) -> f64 {
	v as f64 / (1u64 << 48) as f64
}

macro_rules! rand48 {
	($($own:ident, $with:ident: $t:ty = $f:expr;)*) => {$(
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $own(d: *mut Drand48Data, out: *mut $t) -> c_int {
			// SAFETY: both pointers are valid.
			unsafe {
				let d = &mut *d;
				let mut x = d.x;
				let v = d.step(&mut x);
				d.x = x;
				*out = $f(v);
			}
			0
		}
		#[unsafe(no_mangle)]
		unsafe extern "C" fn $with(x: *mut [u16; 3], d: *mut Drand48Data, out: *mut $t) -> c_int {
			// SAFETY: all pointers are valid.
			unsafe { *out = $f((*d).step(&mut *x)) }
			0
		}
	)*};
}

rand48! {
	drand48_r, erand48_r: f64 = as_double;
	lrand48_r, nrand48_r: c_long = |v| (v >> 17) as c_long;
	mrand48_r, jrand48_r: c_long = |v| (v >> 16) as i32 as c_long;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn srand48_r(seed: c_long, d: *mut Drand48Data) -> c_int {
	// SAFETY: `d` is writable.
	unsafe {
		(*d).x = [0x330e, seed as u16, (seed >> 16) as u16];
		(*d).a = 0x5_deec_e66d;
		(*d).c = 0xb;
		(*d).init = 1;
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn seed48_r(seed: *const [u16; 3], d: *mut Drand48Data) -> c_int {
	// SAFETY: both pointers are valid.
	unsafe {
		(*d).old = (*d).x;
		(*d).x = *seed;
		(*d).a = 0x5_deec_e66d;
		(*d).c = 0xb;
		(*d).init = 1;
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn lcong48_r(p: *const [u16; 7], d: *mut Drand48Data) -> c_int {
	// SAFETY: both pointers are valid.
	unsafe {
		let p = *p;
		(*d).x = [p[0], p[1], p[2]];
		(*d).a = p[3] as u64 | (p[4] as u64) << 16 | (p[5] as u64) << 32;
		(*d).c = p[6];
		(*d).init = 1;
	}
	0
}

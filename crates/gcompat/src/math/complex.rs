//! Complex functions. Annex G of ISO C says what they return for infinities,
//! NaNs and zeros; where it leaves a sign open, that of the argument is kept.

use super::big::Big;
use super::constants::PI;
use super::{DIVBYZERO, Val, raise};

/// Real and imaginary part.
pub type Complex = (Val, Val);

#[cfg(target_arch = "x86_64")]
fn zero(neg: bool) -> Val {
	Val::Num(Big::ZERO.signed(neg))
}

/// pi times `n` / 4.
fn quarters(n: u64, neg: bool) -> Val {
	Val::Num(PI.scale(-2).times(n).signed(neg))
}

pub fn log(x: Val, y: Val) -> Complex {
	use Val::*;
	match (x, y) {
		(Inf(x), Inf(y)) => (Inf(false), quarters(if x { 3 } else { 1 }, y)),
		(Inf(_), Nan) | (Nan, Inf(_)) => (Inf(false), Nan),
		(Inf(x), Num(y)) => (Inf(false), quarters(if x { 4 } else { 0 }, y.neg)),
		(Num(_), Inf(y)) => (Inf(false), quarters(2, y)),
		(Num(x), Num(y)) => {
			let angle = if y.is_zero() { quarters(if x.neg { 4 } else { 0 }, y.neg) } else { Num(Big::atan2(y, x)) };
			if x.is_zero() && y.is_zero() {
				raise(DIVBYZERO);
				return (Inf(true), angle);
			}
			// |z|^2 - 1 is exact, so the real part stays good where |z| is near one.
			let (large, small) = if x.abs().less(&y.abs()) { (y, x) } else { (x, y) };
			let t = if (0..=1).contains(&large.e) {
				large.square().sub(Big::ONE).add(small.square()).ln_1p()
			} else {
				large.square().add(small.square()).ln()
			};
			(Num(if t.is_zero() { Big::ZERO } else { t.scale(-1) }), angle)
		}
		_ => (Nan, Nan),
	}
}

/// The rest exists for x86's _Float128. For the other types musl has it.
#[cfg(target_arch = "x86_64")]
#[allow(improper_ctypes_definitions)]
mod quad {
	use super::super::ops::{negated, product};
	use super::super::{Call, INVALID, Mode, QUAD, ops};
	use super::*;
	use crate::util;
	use Val::*;

	fn neg(v: &Val) -> bool {
		match v {
			Nan => false,
			Inf(n) => *n,
			Num(b) => b.neg,
		}
	}

	/// With the sign flipped when `flip` is set.
	fn flip(v: Val, flip: bool) -> Val {
		if flip { negated(v) } else { v }
	}

	fn sin_cos(y: Big) -> (Big, Big) {
		if y.is_zero() { (y, Big::ONE) } else { y.sin_cos() }
	}

	/// Neither a number nor allowed: an infinite angle.
	fn no_angle(y: &Val) {
		if let Inf(_) = y {
			raise(INVALID);
		}
	}

	pub fn exp(x: Val, y: Val) -> Complex {
		let Num(y) = y else {
			return match x {
				Inf(true) => (zero(false), zero(neg(&y))),
				Inf(false) => (Inf(false), Nan),
				_ => (Nan, Nan),
			};
		};
		let (s, c) = sin_cos(y);
		match x {
			Nan => (Nan, if y.is_zero() { Num(y) } else { Nan }),
			Inf(true) => (zero(c.neg), zero(s.neg)),
			Inf(false) => (Inf(c.neg), if y.is_zero() { Num(y) } else { Inf(s.neg) }),
			Num(x) => {
				let e = x.exp();
				(Num(e.mul(c)), Num(e.mul(s)))
			}
		}
	}

	pub fn sinh(x: Val, y: Val) -> Complex {
		let Num(y) = y else {
			no_angle(&y);
			return match x {
				Num(b) if b.is_zero() => (x, Nan),
				Inf(_) => (x, Nan),
				_ => (Nan, Nan),
			};
		};
		let (s, c) = sin_cos(y);
		match x {
			Nan => (Nan, if y.is_zero() { Num(y) } else { Nan }),
			Inf(n) => (Inf(n != c.neg), if y.is_zero() { Num(y) } else { Inf(s.neg) }),
			Num(x) => (Num(x.sinh().mul(c)), Num(x.cosh().mul(s))),
		}
	}

	pub fn cosh(x: Val, y: Val) -> Complex {
		let Num(y) = y else {
			no_angle(&y);
			return match x {
				Num(b) if b.is_zero() => (Nan, zero(false)),
				Inf(_) => (Inf(false), Nan),
				_ => (Nan, Nan),
			};
		};
		let (s, c) = sin_cos(y);
		match x {
			Nan => (Nan, if y.is_zero() { Num(y) } else { Nan }),
			Inf(n) => (Inf(c.neg), if y.is_zero() { zero(y.neg != n) } else { Inf(s.neg != n) }),
			Num(x) => (Num(x.cosh().mul(c)), Num(x.sinh().mul(s))),
		}
	}

	pub fn tanh(x: Val, y: Val) -> Complex {
		let one = |neg| Num(Big::ONE.signed(neg));
		match (x, y) {
			(Inf(n), Num(y)) => {
				let (s, c) = sin_cos(y);
				(one(n), zero(s.neg != c.neg))
			}
			(Inf(n), y) => (one(n), zero(neg(&y))),
			(Num(x), Num(y)) => {
				let (s, c) = sin_cos(y);
				if x.e > 8 {
					// The square of e^x is all that counts.
					let small = x.abs().scale(1).neg().exp().scale(2);
					return (one(x.neg), Num(s.mul(c).mul(small)));
				}
				let (sh, ch) = (x.sinh(), x.cosh());
				let d = sh.square().add(c.square());
				(Num(sh.mul(ch).div(d)), Num(s.mul(c).div(d)))
			}
			(Num(b), y) => {
				no_angle(&y);
				(if b.is_zero() { x } else { Nan }, Nan)
			}
			(Nan, Num(b)) if b.is_zero() => (Nan, y),
			_ => (Nan, Nan),
		}
	}

	pub fn sqrt(x: Val, y: Val) -> Complex {
		match (x, y) {
			(_, Inf(_)) => (Inf(false), y),
			(Inf(true), Nan) => (Nan, Inf(false)),
			(Inf(false), Nan) => (Inf(false), Nan),
			(Inf(true), Num(y)) => (zero(false), Inf(y.neg)),
			(Inf(false), Num(y)) => (Inf(false), zero(y.neg)),
			(Num(x), Num(y)) => {
				if x.is_zero() && y.is_zero() {
					return (zero(false), Num(y));
				}
				let t = x.abs().add(x.square().add(y.square()).sqrt()).scale(-1).sqrt();
				let other = y.abs().div(t.scale(1));
				let (re, im) = if x.neg { (other, t) } else { (t, other) };
				(Num(re.abs()), Num(im.signed(y.neg)))
			}
			_ => (Nan, Nan),
		}
	}

	/// For a point with `a, b >= 0`: the size of the real part of asinh(a + bi),
	/// then its imaginary part, and pi/2 less that. The foci are at i and -i; the
	/// sums below have no terms that cancel.
	fn ellipse(a: Big, b: Big) -> (Big, Big, Big) {
		let over = b.add(Big::ONE);
		let under = b.sub(Big::ONE);
		let q = a.square();
		let far = q.add(over.square()).sqrt();
		let near = q.add(under.square()).sqrt();
		let far = q.div(far.add(over));
		let share = |d: Big| if q.is_zero() { Big::ZERO } else { q.div(near.add(d)) };
		// Half the sum of both distances, less 1 and less b.
		let (less_one, less_b) = if under.neg {
			(far.add(share(under.abs())), far.add(near.add(under.abs())))
		} else {
			(far.add(near.add(under)), far.add(share(under)))
		};
		let (t, d) = (less_one.scale(-1), less_b.scale(-1));
		let size = t.add(t.mul(t.add(Big::TWO)).sqrt()).ln_1p();
		let leg = d.mul(d.add(b.scale(1))).sqrt();
		if b.is_zero() {
			return (size, Big::ZERO, PI.scale(-1));
		}
		let rest = if leg.is_zero() { Big::ZERO } else { Big::atan2(leg, b) };
		(size, Big::atan2(b, leg), rest)
	}

	pub fn asinh(x: Val, y: Val) -> Complex {
		match (x, y) {
			(Inf(_), Num(y)) => (x, zero(y.neg)),
			(Inf(_), Inf(n)) => (x, quarters(1, n)),
			(Inf(_), Nan) => (x, Nan),
			(Num(x), Inf(n)) => (Inf(x.neg), quarters(2, n)),
			(Nan, Inf(_)) => (Inf(false), Nan),
			(Nan, Num(b)) if b.is_zero() => (Nan, y),
			(Num(x), Num(y)) => {
				let (size, angle, _) = ellipse(x.abs(), y.abs());
				(Num(size.signed(x.neg)), Num(angle.signed(y.neg)))
			}
			_ => (Nan, Nan),
		}
	}

	pub fn acos(x: Val, y: Val) -> Complex {
		match (x, y) {
			(Num(_), Inf(n)) => (quarters(2, false), Inf(!n)),
			(Inf(x), Inf(n)) => (quarters(if x { 3 } else { 1 }, false), Inf(!n)),
			(Nan, Inf(n)) => (Nan, Inf(!n)),
			(Inf(x), Num(y)) => (quarters(if x { 4 } else { 0 }, false), Inf(!y.neg)),
			(Inf(_), Nan) => (Nan, Inf(true)),
			(Num(b), Nan) if b.is_zero() => (quarters(2, false), Nan),
			(Num(x), Num(y)) => {
				let (size, _, rest) = ellipse(y.abs(), x.abs());
				(Num(if x.neg { PI.sub(rest) } else { rest }), Num(size.signed(!y.neg)))
			}
			_ => (Nan, Nan),
		}
	}

	pub fn acosh(x: Val, y: Val) -> Complex {
		let below = neg(&y);
		let (angle, size) = acos(x, y);
		(flip(size, neg(&size)), flip(angle, below))
	}

	pub fn atanh(x: Val, y: Val) -> Complex {
		match (x, y) {
			(Nan, Inf(n)) => (zero(false), quarters(2, n)),
			(Inf(x), Nan) => (zero(x), Nan),
			(Num(b), Nan) => (if b.is_zero() { x } else { Nan }, Nan),
			(Nan, _) => (Nan, Nan),
			(x, Inf(n)) => (zero(neg(&x)), quarters(2, n)),
			(Inf(x), Num(y)) => (zero(x), quarters(2, y.neg)),
			(Num(x), Num(y)) => {
				let (a, b) = (x.abs(), y.abs());
				let (less, more, q) = (Big::ONE.sub(a), Big::ONE.add(a), b.square());
				let d = less.square().add(q);
				if d.is_zero() {
					raise(DIVBYZERO);
					return (Inf(x.neg), Num(y));
				}
				let re = a.scale(2).div(d).ln_1p().scale(-2);
				let run = less.mul(more).sub(q);
				let im = if b.is_zero() && !run.neg { b } else { Big::atan2(b.scale(1), run).scale(-1) };
				(Num(re.signed(x.neg)), Num(im.signed(y.neg)))
			}
		}
	}

	/// `f(z) = -i g(iz)`, which makes a circular function of a hyperbolic one.
	fn turned(g: fn(Val, Val) -> Complex, x: Val, y: Val) -> Complex {
		let (a, b) = g(negated(y), x);
		(b, negated(a))
	}
	pub fn sin(x: Val, y: Val) -> Complex {
		turned(sinh, x, y)
	}
	pub fn cos(x: Val, y: Val) -> Complex {
		cosh(negated(y), x)
	}
	pub fn tan(x: Val, y: Val) -> Complex {
		turned(tanh, x, y)
	}
	pub fn asin(x: Val, y: Val) -> Complex {
		turned(asinh, x, y)
	}
	pub fn atan(x: Val, y: Val) -> Complex {
		turned(atanh, x, y)
	}

	fn sum(a: Val, b: Val) -> Val {
		match (a, b) {
			(Num(a), Num(b)) => Num(a.add(b)),
			(Inf(a), Inf(b)) if a != b => Nan,
			(Inf(a), Num(_) | Inf(_)) | (Num(_), Inf(a)) => Inf(a),
			_ => Nan,
		}
	}

	/// A product. An infinite factor makes an infinite one, even where the parts
	/// alone come out as NaN.
	fn times((a, b): Complex, (c, d): Complex) -> Complex {
		let p = |x, y| product(x, y).unwrap_or(Nan);
		let whole = |a, b, c, d| (sum(p(a, c), negated(p(b, d))), sum(p(a, d), p(b, c)));
		let r = whole(a, b, c, d);
		let infinite = |x: &Val, y: &Val| matches!(x, Inf(_)) || matches!(y, Inf(_));
		let (first, second) = (infinite(&a, &b), infinite(&c, &d));
		if !matches!(r, (Nan, Nan)) || !first && !second {
			return r;
		}
		// Infinite parts count as one, others as zero.
		let unit = |v: Val| Num(if let Inf(_) = v { Big::ONE } else { Big::ZERO }.signed(neg(&v)));
		let number = |v: Val| if let Nan = v { zero(false) } else { v };
		let (a, b) = if first { (unit(a), unit(b)) } else { (number(a), number(b)) };
		let (c, d) = if second { (unit(c), unit(d)) } else { (number(c), number(d)) };
		let (x, y) = whole(a, b, c, d);
		let far = |v: Val| match v {
			Num(b) if b.is_zero() => Nan,
			v => Inf(neg(&v)),
		};
		(far(x), far(y))
	}

	pub fn pow(z: Complex, w: Complex) -> Complex {
		let (x, y) = times(w, log(z.0, z.1));
		exp(x, y)
	}

	// ---- Exports --------------------------------------------------------------

	type Slot = [u64; 2];
	/// Complex _Float128 goes through memory: arguments on the stack, the result
	/// where the caller says.
	type Pair = [Slot; 2];

	/// # Safety
	/// `out` must be writable. Complex functions leave errno alone.
	unsafe fn give(out: *mut Pair, (x, y): Complex) -> *mut Pair {
		for (i, v) in [x, y].into_iter().enumerate() {
			let raw = match v {
				Nan => QUAD.inf() | QUAD.quiet_bit(),
				Inf(n) => QUAD.with_sign(QUAD.inf(), n),
				Num(b) => {
					let (raw, flags) = QUAD.round(b.snap(), Mode::current());
					raise(flags);
					raw
				}
			};
			// SAFETY: as described.
			unsafe { QUAD.store(out.cast::<Slot>().add(i).cast(), raw) };
		}
		out
	}

	fn raw(z: &Pair, i: usize) -> u128 {
		(z[i][1] as u128) << 64 | z[i][0] as u128
	}
	fn read(z: &Pair) -> Complex {
		(QUAD.decode(raw(z, 0)), QUAD.decode(raw(z, 1)))
	}

	macro_rules! complex {
		($($name:ident $f:path;)*) => {$(
			#[unsafe(no_mangle)]
			unsafe extern "C" fn $name(out: *mut Pair, z: Pair) -> *mut Pair {
				let (x, y) = read(&z);
				// SAFETY: the caller's space for the result.
				unsafe { give(out, $f(x, y)) }
			}
		)*};
	}
	complex! {
		cexpf128 exp;
		clogf128 log;
		csqrtf128 sqrt;
		csinf128 sin;
		ccosf128 cos;
		ctanf128 tan;
		csinhf128 sinh;
		ccoshf128 cosh;
		ctanhf128 tanh;
		casinf128 asin;
		cacosf128 acos;
		catanf128 atan;
		casinhf128 asinh;
		cacoshf128 acosh;
		catanhf128 atanh;
	}

	#[unsafe(no_mangle)]
	unsafe extern "C" fn cpowf128(out: *mut Pair, z: Pair, w: Pair) -> *mut Pair {
		// SAFETY: as above.
		unsafe { give(out, pow(read(&z), read(&w))) }
	}

	const SIGN: u64 = 1 << 63;

	#[unsafe(no_mangle)]
	unsafe extern "C" fn conjf128(out: *mut Pair, z: Pair) -> *mut Pair {
		// SAFETY: as above.
		unsafe { *out = [z[0], [z[1][0], z[1][1] ^ SIGN]] };
		out
	}

	/// All infinities are one.
	#[unsafe(no_mangle)]
	unsafe extern "C" fn cprojf128(out: *mut Pair, z: Pair) -> *mut Pair {
		let infinite = [0, 1].iter().any(|&i| QUAD.size(raw(&z, i)) == QUAD.inf());
		let z = if infinite { [[0, (QUAD.inf() >> 64) as u64], [0, z[1][1] & SIGN]] } else { z };
		// SAFETY: as above.
		unsafe { *out = z };
		out
	}

	/// A real function of two values.
	fn part(op: fn(&mut Call), x: Slot, y: Slot) -> Slot {
		let z = [x, y];
		let before = util::errno();
		let mut c = Call { f: &QUAD, to: &QUAD, a: [raw(&z, 0), raw(&z, 1), 0], i: 0, j: 0, out: [0; 2], int: 0 };
		op(&mut c);
		util::set_errno(before);
		[c.out[0] as u64, (c.out[0] >> 64) as u64]
	}

	/// A _Float128 result: any type that is returned in %xmm0.
	type Quad = core::arch::x86_64::__m128i;

	macro_rules! real {
		($($name:ident $z:ident $f:expr;)*) => {$(
			#[unsafe(no_mangle)]
			unsafe extern "C" fn $name($z: Pair) -> Quad {
				let r: Slot = $f;
				// SAFETY: both are 16 bytes.
				unsafe { core::mem::transmute(r) }
			}
		)*};
	}
	real! {
		crealf128 z z[0];
		cimagf128 z z[1];
		cabsf128 z part(ops::hypot, z[0], z[1]);
		cargf128 z part(ops::atan2, z[1], z[0]);
	}
}

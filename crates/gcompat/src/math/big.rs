//! A binary floating-point number with 256 bits of precision.
//!
//! Sums, products, quotients and roots carry a sticky lowest bit: it is set when
//! anything below it was cut off. Every format we round to has at most 113 bits,
//! so rounding the result once gives the correctly rounded answer. The functions
//! further down are series; they are good to about 240 bits.

use super::constants::{EULER, HALF_LN_2PI, LN_2, LN_10, PI, TWO_OVER_PI};
use core::cmp::Ordering;

/// `0.m * 2^e`, with the top bit of `m` set unless the number is zero.
#[derive(Clone, Copy, Debug)]
pub struct Big {
	pub neg: bool,
	pub e: i64,
	/// Lowest word first.
	pub m: [u64; 4],
}

/// Shifts right and keeps the sticky bit.
fn shr<const N: usize>(m: [u64; N], by: i64) -> [u64; N] {
	if by <= 0 {
		return m;
	}
	let mut r = [0; N];
	if by >= 64 * N as i64 {
		r[0] = m.iter().any(|&w| w != 0) as u64;
		return r;
	}
	let (words, bits) = (by as usize / 64, by as u32 % 64);
	for i in 0..N - words {
		r[i] = m[i + words] >> bits;
		if bits != 0 && i + words + 1 < N {
			r[i] |= m[i + words + 1] << (64 - bits);
		}
	}
	let lost = m[..words].iter().any(|&w| w != 0) || bits != 0 && m[words] << (64 - bits) != 0;
	r[0] |= lost as u64;
	r
}

fn shl<const N: usize>(m: [u64; N], by: u32) -> [u64; N] {
	let (words, bits) = (by as usize / 64, by % 64);
	let mut r = [0; N];
	for i in words..N {
		r[i] = m[i - words] << bits;
		if bits != 0 && i > words {
			r[i] |= m[i - words - 1] >> (64 - bits);
		}
	}
	r
}

fn leading<const N: usize>(m: &[u64; N]) -> u32 {
	let mut n = 0;
	for w in m.iter().rev() {
		n += w.leading_zeros();
		if *w != 0 {
			break;
		}
	}
	n
}

fn add_words<const N: usize>(a: &[u64; N], b: &[u64; N]) -> ([u64; N], bool) {
	let (mut r, mut carry) = ([0; N], false);
	for i in 0..N {
		(r[i], carry) = a[i].carrying_add(b[i], carry);
	}
	(r, carry)
}

fn sub_words<const N: usize>(a: &[u64; N], b: &[u64; N]) -> [u64; N] {
	let (mut r, mut borrow) = ([0; N], false);
	for i in 0..N {
		(r[i], borrow) = a[i].borrowing_sub(b[i], borrow);
	}
	r
}

fn cmp_words<const N: usize>(a: &[u64; N], b: &[u64; N]) -> Ordering {
	a.iter().rev().cmp(b.iter().rev())
}

fn wide(m: &[u64; 4]) -> [u64; 5] {
	[0, m[0], m[1], m[2], m[3]]
}

impl Big {
	pub const ZERO: Big = Big { neg: false, e: 0, m: [0; 4] };
	pub const ONE: Big = Big { neg: false, e: 1, m: [0, 0, 0, 1 << 63] };
	pub const HALF: Big = Big { neg: false, e: 0, m: [0, 0, 0, 1 << 63] };
	pub const TWO: Big = Big { neg: false, e: 2, m: [0, 0, 0, 1 << 63] };
	/// Too large or too small for any format.
	const FAR: i64 = 1 << 40;

	pub fn is_zero(&self) -> bool {
		self.m[3] == 0
	}

	/// `0.m * 2^e` for any `m` of five words.
	fn from_words(neg: bool, e: i64, m: [u64; 5]) -> Big {
		let n = leading(&m);
		if n == 320 {
			return Big { neg, ..Big::ZERO };
		}
		let m = shl(m, n);
		Big { neg, e: e - n as i64, m: [m[1] | (m[0] != 0) as u64, m[2], m[3], m[4]] }
	}

	pub fn from_u128(v: u128) -> Big {
		Big::from_words(false, 128, [0, 0, 0, v as u64, (v >> 64) as u64])
	}

	/// An integer of any size, lowest limb first, times `2^e`. `more` says that
	/// something small was cut off.
	pub fn from_limbs(limbs: &[u32], e: i64, more: bool) -> Big {
		let mut m = [0u64; 5];
		let cut = limbs.len().saturating_sub(10);
		let pad = 10usize.saturating_sub(limbs.len());
		for (i, l) in limbs[cut..].iter().enumerate() {
			m[(i + pad) / 2] |= (*l as u64) << (32 * ((i + pad) % 2));
		}
		m[0] |= (more || limbs[..cut].iter().any(|l| *l != 0)) as u64;
		Big::from_words(false, e + 32 * limbs.len() as i64, m)
	}

	pub fn from_i64(v: i64) -> Big {
		Big { neg: v < 0, ..Big::from_u128(v.unsigned_abs() as u128) }
	}

	pub fn neg(self) -> Big {
		Big { neg: !self.neg, ..self }
	}

	pub fn abs(self) -> Big {
		Big { neg: false, ..self }
	}

	pub fn signed(self, neg: bool) -> Big {
		Big { neg, ..self }
	}

	/// Times `2^n`.
	pub fn scale(self, n: i64) -> Big {
		Big { e: self.e.saturating_add(n).clamp(-Big::FAR * 2, Big::FAR * 2), ..self }
	}

	pub fn add(self, o: Big) -> Big {
		if self.is_zero() || o.is_zero() {
			return if o.is_zero() { self } else { o };
		}
		let (a, b) = if self.e >= o.e { (self, o) } else { (o, self) };
		let (x, y) = (wide(&a.m), shr(wide(&b.m), a.e - b.e));
		if a.neg == b.neg {
			let (s, carry) = add_words(&x, &y);
			if carry {
				let mut s = shr(s, 1);
				s[4] |= 1 << 63;
				return Big::from_words(a.neg, a.e + 1, s);
			}
			return Big::from_words(a.neg, a.e, s);
		}
		match cmp_words(&x, &y) {
			Ordering::Equal => Big::ZERO,
			Ordering::Greater => Big::from_words(a.neg, a.e, sub_words(&x, &y)),
			Ordering::Less => Big::from_words(b.neg, a.e, sub_words(&y, &x)),
		}
	}

	pub fn sub(self, o: Big) -> Big {
		self.add(o.neg())
	}

	pub fn mul(self, o: Big) -> Big {
		let neg = self.neg != o.neg;
		if self.is_zero() || o.is_zero() {
			return Big { neg, ..Big::ZERO };
		}
		let mut p = [0u64; 8];
		for i in 0..4 {
			let mut carry = 0;
			for j in 0..4 {
				(p[i + j], carry) = self.m[i].carrying_mul_add(o.m[j], carry, p[i + j]);
			}
			p[i + 4] = carry;
		}
		let lost = p[0] | p[1] | p[2] != 0;
		Big::from_words(neg, self.e + o.e, [p[3] | lost as u64, p[4], p[5], p[6], p[7]])
	}

	pub fn square(self) -> Big {
		self.mul(self)
	}

	pub fn div(self, o: Big) -> Big {
		let neg = self.neg != o.neg;
		if self.is_zero() {
			return Big { neg, ..Big::ZERO };
		}
		// One quotient bit per step, the first with weight one. The remainder stays
		// below twice the divisor.
		let (d, mut r) = ([o.m[0], o.m[1], o.m[2], o.m[3], 0], [self.m[0], self.m[1], self.m[2], self.m[3], 0]);
		let mut q = [0u64; 5];
		for i in (0..=256).rev() {
			if cmp_words(&r, &d) != Ordering::Less {
				r = sub_words(&r, &d);
				q[i / 64] |= 1 << (i % 64);
			}
			r = shl(r, 1);
		}
		q = shl(q, 1);
		q[0] |= (r != [0; 5]) as u64;
		Big::from_words(neg, self.e - o.e + 63, q)
	}

	/// Divides by a number below 2^32, much faster than `div`. Works on halves of
	/// words: 128-bit division would drag in code that needs Rust's unwinder.
	pub fn over(self, d: u64) -> Big {
		debug_assert!(d >> 32 == 0);
		let mut r = 0u64;
		let mut q = [0; 5];
		for (i, w) in wide(&self.m).into_iter().enumerate().rev() {
			let high = (r << 32) | (w >> 32);
			let low = ((high % d) << 32) | (w & 0xffff_ffff);
			q[i] = ((high / d) << 32) | (low / d);
			r = low % d;
		}
		q[0] |= (r != 0) as u64;
		Big::from_words(self.neg, self.e, q)
	}

	pub fn times(self, n: u64) -> Big {
		self.mul(Big::from_u128(n as u128))
	}

	/// The square root of a number that is not negative.
	pub fn sqrt(self) -> Big {
		if self.is_zero() {
			return self;
		}
		// An even exponent; then the root of the 512-bit fraction, bit by bit.
		let odd = self.e & 1;
		let m = shr([0, self.m[0], self.m[1], self.m[2], self.m[3]], odd);
		let bit = |i: usize| if i >= 192 { m[(i - 192) / 64] >> ((i - 192) % 64) & 1 } else { 0 };
		let (mut root, mut rest) = ([0u64; 5], [0u64; 5]);
		for i in (0..256).rev() {
			rest = shl(rest, 2);
			rest[0] |= bit(2 * i + 1) << 1 | bit(2 * i);
			let mut t = shl(root, 2);
			t[0] |= 1;
			root = shl(root, 1);
			if cmp_words(&rest, &t) != Ordering::Less {
				rest = sub_words(&rest, &t);
				root[0] |= 1;
			}
		}
		let low = if rest != [0; 5] { 1 << 63 } else { 0 };
		Big::from_words(false, (self.e + odd) / 2, [low, root[0], root[1], root[2], root[3]])
	}

	pub fn cmp(&self, o: &Big) -> Ordering {
		match (self.is_zero(), o.is_zero()) {
			(true, true) => return Ordering::Equal,
			(true, false) => return if o.neg { Ordering::Greater } else { Ordering::Less },
			(false, true) => return if self.neg { Ordering::Less } else { Ordering::Greater },
			_ => {}
		}
		let size = |a: &Big, b: &Big| a.e.cmp(&b.e).then_with(|| cmp_words(&a.m, &b.m));
		match (self.neg, o.neg) {
			(false, true) => Ordering::Greater,
			(true, false) => Ordering::Less,
			(false, false) => size(self, o),
			(true, true) => size(o, self),
		}
	}

	pub fn less(&self, o: &Big) -> bool {
		self.cmp(o) == Ordering::Less
	}

	/// The part before the point.
	pub fn trunc(self) -> Big {
		if self.e <= 0 {
			return Big { neg: self.neg, ..Big::ZERO };
		}
		let mut m = self.m;
		for (i, w) in m.iter_mut().enumerate() {
			// Bits of this word that lie behind the point.
			let below = 256 - self.e - 64 * i as i64;
			if below >= 64 {
				*w = 0;
			} else if below > 0 {
				*w &= u64::MAX << below;
			}
		}
		Big { m, ..self }
	}

	pub fn is_integer(&self) -> bool {
		self.is_zero() || self.trunc().m == self.m
	}

	/// The low 64 bits of the size of an integer.
	pub fn low_bits(&self) -> u64 {
		match self.e {
			e if e <= 0 => 0,
			e if e <= 256 => shr([self.m[0], self.m[1], self.m[2], self.m[3], 0], 256 - e)[0],
			_ => 0,
		}
	}

	/// Nearest integer, halves away from zero.
	pub fn round(self) -> Big {
		if self.is_integer() {
			return self;
		}
		self.add(Big::HALF.signed(self.neg)).trunc().signed(self.neg)
	}

	/// As an integer, limited to the range of `i64`.
	pub fn to_i64(self) -> i64 {
		if self.e > 63 {
			return if self.neg { i64::MIN } else { i64::MAX };
		}
		let v = self.trunc().low_bits() as i64;
		if self.neg { -v } else { v }
	}

	/// Cleans up what a series left in the last bits, so that a result which
	/// ought to be exact is exact.
	pub fn snap(self) -> Big {
		const UNIT: u64 = 1 << 24;
		let mut m = wide(&self.m);
		let carry;
		(m, carry) = add_words(&m, &[0, UNIT / 2, 0, 0, 0]);
		m[1] &= !(UNIT - 1);
		if carry { Big { m: Big::ONE.m, e: self.e + 1, ..self } } else { Big { m: [m[1], m[2], m[3], m[4]], ..self } }
	}

	// ---- Exponential and logarithm ----------------------------------------------

	/// `sum` of terms that `next` derives from the one before, until they stop
	/// counting.
	fn series(first: Big, mut next: impl FnMut(Big, u64) -> Big) -> Big {
		let (mut sum, mut t) = (first, first);
		for k in 1..4000 {
			t = next(t, k);
			if t.is_zero() || t.e < sum.e - 260 {
				break;
			}
			sum = sum.add(t);
		}
		sum
	}

	/// `e^x - 1`, exact in relative terms near zero.
	pub fn exp_m1(self) -> Big {
		if self.is_zero() {
			return self;
		}
		if self.e < 0 {
			return Big::series(self, |t, k| t.mul(self).over(k + 1));
		}
		self.exp().sub(Big::ONE)
	}

	pub fn exp(self) -> Big {
		if self.e > 24 {
			return if self.neg { Big::ONE.scale(-Big::FAR) } else { Big::ONE.scale(Big::FAR) };
		}
		let k = self.div(LN_2).round();
		let r = self.sub(k.mul(LN_2)).scale(-8);
		let mut v = Big::series(Big::ONE, |t, k| t.mul(r).over(k));
		for _ in 0..8 {
			v = v.square();
		}
		v.scale(k.to_i64())
	}

	/// `ln(1 + x)` for `x > -1`, exact in relative terms near zero.
	pub fn ln_1p(self) -> Big {
		if self.is_zero() {
			return self;
		}
		if self.e >= 0 {
			return Big::ONE.add(self).ln();
		}
		let s = self.div(self.add(Big::TWO));
		s.odd_series(s.square()).scale(1)
	}

	/// `x + x q / 3 + x q^2 / 5 + ...`
	fn odd_series(self, q: Big) -> Big {
		let (mut power, mut sum) = (self, self);
		for k in 1..400 {
			power = power.mul(q);
			let t = power.over(2 * k + 1);
			if t.is_zero() || t.e < sum.e - 260 {
				break;
			}
			sum = sum.add(t);
		}
		sum
	}

	/// The logarithm of a positive number.
	pub fn ln(self) -> Big {
		// The factor left over lies between 0.75 and 1.5.
		let high = self.m[3] >> 62 & 1 != 0;
		let k = self.e - !high as i64;
		let rest = Big { e: !high as i64, ..self }.sub(Big::ONE);
		let part = rest.ln_1p();
		if k == 0 { part } else { LN_2.mul(Big::from_i64(k)).add(part) }
	}

	pub fn exp10(self) -> Big {
		self.mul(LN_10).exp()
	}

	pub fn sinh(self) -> Big {
		let t = self.abs().exp_m1();
		// (t + t / (t + 1)) / 2
		t.add(t.div(t.add(Big::ONE))).scale(-1).signed(self.neg)
	}

	pub fn cosh(self) -> Big {
		let t = self.exp();
		t.add(Big::ONE.div(t)).scale(-1)
	}

	pub fn tanh(self) -> Big {
		if self.e > 10 {
			return Big::ONE.sub(Big::ONE.scale(-200)).signed(self.neg);
		}
		let t = self.scale(1).exp_m1();
		t.div(t.add(Big::TWO))
	}

	pub fn asinh(self) -> Big {
		// ln(1 + x + x^2 / (1 + sqrt(1 + x^2)))
		let x = self.abs();
		let s = x.square();
		let r = x.add(s.div(Big::ONE.add(Big::ONE.add(s).sqrt()))).ln_1p();
		r.signed(self.neg)
	}

	/// For `x >= 1`.
	pub fn acosh(self) -> Big {
		let t = self.sub(Big::ONE);
		t.add(t.mul(t.add(Big::TWO)).sqrt()).ln_1p()
	}

	/// For `|x| < 1`.
	pub fn atanh(self) -> Big {
		let x = self.abs();
		x.scale(1).div(Big::ONE.sub(x)).ln_1p().scale(-1).signed(self.neg)
	}

	// ---- Circular functions -----------------------------------------------------

	/// Sine and cosine for sizes up to about one.
	fn sin_cos_small(self) -> (Big, Big) {
		if self.is_zero() {
			return (self, Big::ONE);
		}
		let q = self.square().neg();
		let sin = Big::series(self, |t, k| t.mul(q).over(2 * k * (2 * k + 1)));
		let cos = Big::series(Big::ONE, |t, k| t.mul(q).over(2 * k * (2 * k - 1)));
		(sin, cos)
	}

	/// Moves a result in the first octant pair to quarter turn `n`.
	fn turn((s, c): (Big, Big), n: u64) -> (Big, Big) {
		match n & 3 {
			0 => (s, c),
			1 => (c, s.neg()),
			2 => (s.neg(), c.neg()),
			_ => (c.neg(), s),
		}
	}

	/// Sine and cosine of `pi x`.
	pub fn sin_cos_pi(self) -> (Big, Big) {
		let x = self.abs();
		let n = x.scale(1).round();
		let r = x.sub(n.scale(-1));
		let (s, c) = Big::turn(r.mul(PI).sin_cos_small(), n.low_bits());
		(s.signed(s.neg != self.neg), c)
	}

	pub fn sin_cos(self) -> (Big, Big) {
		let x = self.abs();
		let (n, r) = if x.e < 0 { (0, x) } else { x.quarter_turns() };
		let (s, c) = Big::turn(r.sin_cos_small(), n);
		(s.signed(s.neg != self.neg), c)
	}

	/// Splits `x >= 0.5` into the nearest number of quarter turns, modulo four,
	/// and the angle that is left.
	fn quarter_turns(self) -> (u64, Big) {
		const WORDS: usize = 10;
		const ALL: usize = WORDS + 4;
		// Words of 2/pi whose product with x is a multiple of four are left out.
		let skip = ((self.e - 258).max(0) / 64) as usize;
		let mut p = [0u64; ALL];
		for i in 0..WORDS {
			let w = TWO_OVER_PI.get(skip + i).copied().unwrap_or(0);
			let at = WORDS - 1 - i;
			let mut carry = 0;
			for j in 0..4 {
				(p[at + j], carry) = self.m[j].carrying_mul_add(w, carry, p[at + j]);
			}
			for q in &mut p[at + 4..] {
				let over;
				(*q, over) = q.overflowing_add(carry);
				carry = over as u64;
			}
		}
		// The point lies `ahead` bits below the top of p.
		let ahead = (self.e - 64 * skip as i64) as usize;
		let bit = |i: usize| if i < 64 * ALL { p[i / 64] >> (i % 64) & 1 } else { 0 };
		let point = 64 * ALL - ahead;
		let mut n = bit(point) | bit(point + 1) << 1;
		let mut f = shl(p, ahead as u32);
		let neg = f[ALL - 1] >> 63 != 0;
		if neg {
			n += 1;
			f = sub_words(&[0; ALL], &f);
		}
		let z = leading(&f);
		let f = shl(f, z);
		let r = Big { neg, e: -(z as i64), m: [f[ALL - 4], f[ALL - 3], f[ALL - 2], f[ALL - 1]] };
		(n, r.mul(PI).scale(-1))
	}

	pub fn atan(self) -> Big {
		if self.is_zero() {
			return self;
		}
		let mut x = self.abs();
		let inverse = Big::ONE.less(&x);
		if inverse {
			x = Big::ONE.div(x);
		}
		let mut halved = 0;
		while x.e > -2 {
			x = x.div(Big::ONE.add(Big::ONE.add(x.square()).sqrt()));
			halved += 1;
		}
		let mut sum = x.odd_series(x.square().neg()).scale(halved);
		if inverse {
			sum = PI.scale(-1).sub(sum);
		}
		sum.signed(self.neg)
	}

	/// The angle of the point (x, y); not both zero.
	pub fn atan2(y: Big, x: Big) -> Big {
		let a = if x.is_zero() || x.abs().less(&y.abs()) {
			let t = if x.is_zero() { Big::ZERO } else { x.abs().div(y.abs()).atan() };
			PI.scale(-1).sub(t)
		} else {
			y.abs().div(x.abs()).atan()
		};
		let a = if x.neg { PI.sub(a) } else { a };
		a.signed(y.neg)
	}

	pub fn asin(self) -> Big {
		if self.is_zero() { self } else { Big::atan2(self, self.leg()) }
	}

	pub fn acos(self) -> Big {
		Big::atan2(self.leg(), self)
	}

	/// `sqrt(1 - x^2)`
	fn leg(self) -> Big {
		Big::ONE.sub(self).mul(Big::ONE.add(self)).sqrt()
	}

	// ---- Gamma and error functions ----------------------------------------------

	/// The logarithm of gamma for `x >= 64`: Stirling's series.
	fn ln_gamma_large(self) -> Big {
		// Bernoulli numbers B(2k), as fractions.
		const B: [(i128, u64); 24] = [
			(1, 6),
			(-1, 30),
			(1, 42),
			(-1, 30),
			(5, 66),
			(-691, 2730),
			(7, 6),
			(-3617, 510),
			(43867, 798),
			(-174611, 330),
			(854513, 138),
			(-236364091, 2730),
			(8553103, 6),
			(-23749461029, 870),
			(8615841276005, 14322),
			(-7709321041217, 510),
			(2577687858367, 6),
			(-26315271553053477373, 1919190),
			(2929993913841559, 6),
			(-261082718496449122051, 13530),
			(1520097643918070802691, 1806),
			(-27833269579301024235023, 690),
			(596451111593912163277961, 282),
			(-5609403368997817686249127547, 46410),
		];
		let mut s = self.sub(Big::HALF).mul(self.ln()).sub(self).add(HALF_LN_2PI);
		let inverse = Big::ONE.div(self);
		let step = inverse.square();
		let mut power = inverse;
		for (k, (n, d)) in B.into_iter().enumerate() {
			let k = 2 * k as u64 + 2;
			let b = Big::from_u128(n.unsigned_abs()).over(d).over(k * (k - 1)).signed(n < 0);
			let t = b.mul(power);
			if t.e < s.e - 260 {
				break;
			}
			s = s.add(t);
			power = power.mul(step);
		}
		s
	}

	/// Pushes `x > 0` up to at least 64; gives the new place and the product passed.
	fn climb(self) -> (Big, Big) {
		let (mut x, mut p) = (self, Big::ONE);
		while x.e < 7 {
			p = p.mul(x);
			x = x.add(Big::ONE);
		}
		(x, p)
	}

	/// Gamma for anything but zero and negative integers.
	pub fn gamma(self) -> Big {
		if self.neg {
			// pi / (sin(pi x) gamma(1 - x))
			let s = self.sin_cos_pi().0;
			return PI.div(s.mul(Big::ONE.sub(self).gamma()));
		}
		if self.is_integer() && self.e <= 7 {
			return Big::series_product(self.low_bits());
		}
		let (x, p) = self.climb();
		x.ln_gamma_large().exp().div(p)
	}

	/// `(n - 1)!`
	fn series_product(n: u64) -> Big {
		(2..n).fold(Big::ONE, |p, k| p.times(k))
	}

	/// The logarithm of `|gamma(x)|`.
	pub fn ln_gamma(self) -> Big {
		if self.neg {
			let s = self.sin_cos_pi().0.abs();
			return PI.div(s).ln().sub(Big::ONE.sub(self).ln_gamma());
		}
		let (x, p) = self.climb();
		x.ln_gamma_large().sub(p.ln())
	}

	pub fn erf(self) -> Big {
		let x = self.abs();
		if x.e > 4 {
			return Big::ONE.sub(Big::ONE.scale(-200)).signed(self.neg);
		}
		// 2 x / sqrt(pi) e^(-x^2) (1 + 2x^2/3 + (2x^2)^2/(3 5) + ...)
		let q = x.square();
		let s = Big::series(Big::ONE, |t, k| t.mul(q).scale(1).over(2 * k + 1));
		s.mul(x).scale(1).mul(q.neg().exp()).div(PI.sqrt()).signed(self.neg)
	}

	pub fn erfc(self) -> Big {
		if self.neg || self.e <= 3 {
			return Big::ONE.sub(self.erf());
		}
		if self.e > 9 {
			return Big::ONE.scale(-Big::FAR);
		}
		// Continued fraction, from the inside out; 48 steps are
		// plenty for x >= 8.
		let q = self.square();
		let mut f = self;
		for k in (1..=48).rev() {
			f = self.add(Big::from_u128(k).scale(-1).div(f));
		}
		q.neg().exp().div(f.mul(PI.sqrt()))
	}

	// ---- Bessel functions -------------------------------------------------------

	/// J and Y of order `n` (0 or 1) for `x >= 64`, by Hankel's expansion.
	fn bessel_large(self, n: u64) -> (Big, Big) {
		let mu = 4 * n * n;
		let (mut p, mut q, mut t) = (Big::ONE, Big::ZERO, Big::ONE);
		for k in 1..200u64 {
			let odd = (2 * k - 1) * (2 * k - 1);
			let f = if mu >= odd { Big::from_u128((mu - odd) as u128) } else { Big::from_u128((odd - mu) as u128).neg() };
			let new = t.mul(f).over(8 * k).div(self);
			if new.is_zero() || new.e < -250 || new.e > t.e {
				break;
			}
			t = new;
			let s = if k & 2 != 0 { t.neg() } else { t };
			if k & 1 != 0 {
				// The signs run + + - - over p0, q1, p2, q3.
				q = q.add(s);
			} else {
				p = p.add(s);
			}
		}
		// cos(x - pi/4 - n pi/2) and its sine, from those of x.
		let (s, c) = self.sin_cos();
		let root = Big::HALF.sqrt();
		let (cos, sin) = (c.add(s).mul(root), s.sub(c).mul(root));
		let (cos, sin) = if n == 1 { (sin, cos.neg()) } else { (cos, sin) };
		let a = Big::TWO.div(PI.mul(self)).sqrt();
		(a.mul(p.mul(cos).sub(q.mul(sin))), a.mul(p.mul(sin).add(q.mul(cos))))
	}

	/// The power series of J, for `x < 64`.
	fn bessel_j_series(self, n: u64) -> Big {
		let h = self.scale(-1);
		let mut first = Big::ONE;
		for k in 1..=n {
			first = first.mul(h).over(k);
			if first.e < -40000 {
				return Big::ONE.scale(-Big::FAR);
			}
		}
		let q = h.square().neg();
		// Terms may grow before they shrink, and the sum can be far smaller.
		let (mut sum, mut t) = (first, first);
		for k in 1..2000 {
			t = t.mul(q).over(k).over(n + k);
			sum = sum.add(t);
			if t.is_zero() || t.e < sum.e - 260 && t.e < first.e - 260 {
				break;
			}
		}
		sum
	}

	/// J of order `n >= 0` for `x > 0`.
	pub fn bessel_j(self, n: u64) -> Big {
		if self.e <= 6 {
			return self.bessel_j_series(n);
		}
		let (zero, one) = (self.bessel_large(0).0, self.bessel_large(1).0);
		if self.e >= 63 || self.to_i64() as u64 >= n {
			// Upwards is stable while the order stays below x.
			let (mut a, mut b) = (zero, one);
			for k in 0..n {
				(a, b) = (b, b.times(2 * (k + 1)).div(self).sub(a));
			}
			return a;
		}
		// J(n) < (e x / 2 n)^n, with e / 2 < 2^0.45.
		let size = self.e - n.ilog2() as i64;
		if (n as i128) * (100 * size as i128 + 45) < -4_000_000 {
			return Big::ONE.scale(-Big::FAR);
		}
		// Beyond x only downwards is stable. Start so far up that the start values
		// no longer matter, and take the scale from J0 or J1.
		let (mut a, mut b, mut top) = (Big::ZERO, Big::ONE, n);
		while b.e < 200 {
			(a, b) = (b, b.times(2 * top).div(self).sub(a));
			top += 1;
		}
		let (mut above, mut here, mut wanted) = (Big::ZERO, Big::ONE, Big::ZERO);
		for k in (1..=top).rev() {
			if k == n {
				wanted = here;
			}
			(above, here) = (here, here.times(2 * k).div(self).sub(above));
		}
		if zero.abs().less(&one.abs()) { wanted.mul(one).div(above) } else { wanted.mul(zero).div(here) }
	}

	/// Y0 and Y1 from their series, for `0 < x < 64`.
	fn bessel_y_series(self) -> (Big, Big) {
		let h = self.scale(-1);
		let q = h.square().neg();
		let l = h.ln().add(EULER);
		// Y0 = 2/pi ((ln(x/2) + g) J0 - sum (-q)^k H(k) / k!^2)
		// Y1 = 2/pi ((ln(x/2) + g) J1 - 1/x - x/4 sum (-q)^k (H(k) + H(k+1)) / (k! (k+1)!))
		let (mut t0, mut t1, mut harmonic) = (Big::ONE, Big::ONE, Big::ZERO);
		let (mut s0, mut s1) = (Big::ZERO, Big::ONE);
		for k in 1..2000 {
			t0 = t0.mul(q).over(k).over(k);
			t1 = t1.mul(q).over(k).over(k + 1);
			harmonic = harmonic.add(Big::ONE.over(k));
			s0 = s0.add(t0.mul(harmonic));
			s1 = s1.add(t1.mul(harmonic.scale(1).add(Big::ONE.over(k + 1))));
			if t0.is_zero() || t0.e < -260 && k > 64 {
				break;
			}
		}
		let two = Big::TWO;
		let y0 = l.mul(self.bessel_j_series(0)).sub(s0).mul(two).div(PI);
		let y1 = l.mul(self.bessel_j_series(1)).sub(Big::ONE.div(self)).sub(self.scale(-2).mul(s1)).mul(two).div(PI);
		(y0, y1)
	}

	/// Y of order `n >= 0` for `x > 0`.
	pub fn bessel_y(self, n: u64) -> Big {
		let (mut a, mut b) = if self.e <= 6 { self.bessel_y_series() } else { (self.bessel_large(0).1, self.bessel_large(1).1) };
		if n == 0 {
			return a;
		}
		for k in 1..n {
			(a, b) = (b, b.times(2 * k).div(self).sub(a));
			if b.e > 40000 {
				break;
			}
		}
		b
	}
}

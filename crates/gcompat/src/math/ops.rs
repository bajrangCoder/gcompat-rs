//! The operations. Special cases follow Annex F and G of C23.

use super::big::Big;
use super::constants::{LN_2, LN_10, PI};
use super::{Call, EDOM, INEXACT, INVALID, Mode, Val, raise};
use crate::util::{errno, set_errno};
use core::cmp::Ordering;
use core::ffi::c_int;

/// Runs `$body` with the first argument as a finite number other than zero.
/// A NaN is passed on, zero returned as it is.
macro_rules! finite {
	($c:ident, |$x:ident| $body:expr, inf($neg:ident) => $inf:expr) => {{
		if $c.nan(1) {
			return;
		}
		match $c.val(0) {
			Val::Nan => {}
			Val::Inf($neg) => $inf,
			Val::Num($x) if $x.is_zero() => $c.zero($x.neg),
			Val::Num($x) => $body,
		}
	}};
}

fn odd(b: &Big) -> bool {
	b.is_integer() && b.low_bits() & 1 != 0
}

fn is_one(b: &Big) -> bool {
	b.cmp(&Big::ONE) == Ordering::Equal
}

// ---- Functions of pi x ----------------------------------------------------------

pub fn sinpi(c: &mut Call) {
	finite!(c, |x| if x.is_integer() { c.zero(x.neg) } else { c.approx(x.sin_cos_pi().0) }, inf(_n) => c.invalid())
}

pub fn cospi(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) => c.approx(x.sin_cos_pi().1.pipe(|v| if v.is_zero() { Big::ZERO } else { v })),
		_ => c.invalid(),
	}
}

pub fn tanpi(c: &mut Call) {
	finite!(c, |x| {
		if x.is_integer() {
			c.zero(x.neg != odd(&x))
		} else if x.scale(1).is_integer() {
			c.pole(x.neg != odd(&x.trunc()))
		} else {
			let (s, k) = x.sin_cos_pi();
			c.approx(s.div(k))
		}
	}, inf(_n) => c.invalid())
}

trait Pipe: Sized {
	fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
		f(self)
	}
}
impl Pipe for Big {}

fn acos_over(c: &mut Call, unit: Option<Big>) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if !Big::ONE.less(&x.abs()) => {
			if is_one(&x) {
				return c.zero(false);
			}
			c.approx(x.acos().pipe(|a| unit.map_or(a, |u| a.div(u))))
		}
		_ => c.invalid(),
	}
}

fn asin_over(c: &mut Call, unit: Option<Big>) {
	finite!(c, |x| {
		if Big::ONE.less(&x.abs()) {
			c.invalid()
		} else {
			c.approx(x.asin().pipe(|a| unit.map_or(a, |u| a.div(u))))
		}
	}, inf(_n) => c.invalid())
}

fn atan_over(c: &mut Call, unit: Option<Big>) {
	let over = |a: Big| unit.map_or(a, |u| a.div(u));
	finite!(c, |x| c.approx(over(x.atan())), inf(n) => c.approx(over(PI.scale(-1).signed(n))))
}

fn atan2_over(c: &mut Call, unit: Option<Big>) {
	if c.nan(2) {
		return;
	}
	let over = |a: Big| unit.map_or(a, |u| a.div(u));
	let eighth = PI.scale(-2);
	let a = match (c.val(0), c.val(1)) {
		(Val::Inf(y), Val::Inf(x)) => eighth.times(if x { 3 } else { 1 }).signed(y),
		(Val::Inf(y), _) => PI.scale(-1).signed(y),
		(Val::Num(y), Val::Inf(x)) => if x { PI } else { Big::ZERO }.signed(y.neg),
		(Val::Num(y), Val::Num(x)) if y.is_zero() => if x.neg { PI } else { Big::ZERO }.signed(y.neg),
		(Val::Num(y), Val::Num(x)) => Big::atan2(y, x),
		_ => return,
	};
	if a.is_zero() { c.zero(a.neg) } else { c.approx(over(a)) }
}

pub fn acospi(c: &mut Call) {
	acos_over(c, Some(PI))
}
pub fn asinpi(c: &mut Call) {
	asin_over(c, Some(PI))
}
pub fn atanpi(c: &mut Call) {
	atan_over(c, Some(PI))
}
pub fn atan2pi(c: &mut Call) {
	atan2_over(c, Some(PI))
}

// ---- Exponentials and logarithms ------------------------------------------------

fn exp_with(c: &mut Call, f: impl Fn(Big) -> Big) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Inf(true) => c.zero(false),
		Val::Num(x) => c.approx(f(x)),
		_ => c.inf(false),
	}
}

pub fn exp(c: &mut Call) {
	exp_with(c, Big::exp)
}
pub fn exp10(c: &mut Call) {
	exp_with(c, Big::exp10)
}

fn exp_m1_with(c: &mut Call, f: impl Fn(Big) -> Big) {
	finite!(c, |x| c.approx(f(x).exp_m1()), inf(n) => if n { c.num(Big::ONE.neg()) } else { c.inf(false) })
}

pub fn expm1(c: &mut Call) {
	exp_m1_with(c, |x| x)
}
pub fn exp2m1(c: &mut Call) {
	exp_m1_with(c, |x| x.mul(LN_2))
}
pub fn exp10m1(c: &mut Call) {
	exp_m1_with(c, |x| x.mul(LN_10))
}

fn log_with(c: &mut Call, base: Option<Big>) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.is_zero() => c.pole(true),
		Val::Num(x) if !x.neg => c.approx(x.ln().pipe(|l| base.map_or(l, |b| l.div(b)))),
		Val::Inf(false) => c.inf(false),
		_ => c.invalid(),
	}
}

pub fn log(c: &mut Call) {
	log_with(c, None)
}
pub fn log2(c: &mut Call) {
	log_with(c, Some(LN_2))
}
pub fn log10(c: &mut Call) {
	log_with(c, Some(LN_10))
}

fn log_1p_with(c: &mut Call, base: Option<Big>) {
	finite!(c, |x| {
		match x.neg.then(|| Big::ONE.cmp(&x.abs())) {
			Some(Ordering::Equal) => c.pole(true),
			Some(Ordering::Less) => c.invalid(),
			_ => c.approx(x.ln_1p().pipe(|l| base.map_or(l, |b| l.div(b)))),
		}
	}, inf(n) => if n { c.invalid() } else { c.inf(false) })
}

pub fn log1p(c: &mut Call) {
	log_1p_with(c, None)
}
pub fn log2p1(c: &mut Call) {
	log_1p_with(c, Some(LN_2))
}
pub fn log10p1(c: &mut Call) {
	log_1p_with(c, Some(LN_10))
}

// ---- Powers ---------------------------------------------------------------------

fn one(c: &mut Call) {
	c.num(Big::ONE);
}

/// `base^n` for whole `n`, or for any exponent when the base is not negative.
fn power(c: &mut Call, x: Val, y: Big) {
	let flip = |neg: bool| neg && odd(&y);
	match x {
		Val::Num(x) if x.is_zero() => {
			if y.neg {
				c.pole(flip(x.neg))
			} else {
				c.zero(flip(x.neg))
			}
		}
		Val::Num(x) => c.approx(y.mul(x.abs().ln()).exp().signed(flip(x.neg))),
		Val::Inf(neg) => {
			if y.neg {
				c.zero(flip(neg))
			} else {
				c.inf(flip(neg))
			}
		}
		Val::Nan => {}
	}
}

pub fn pown(c: &mut Call) {
	if c.i == 0 && !c.f.is_signaling(c.a[0]) {
		return one(c);
	}
	if !c.nan(1) {
		power(c, c.val(0), Big::from_i64(c.i));
	}
}

pub fn powr(c: &mut Call) {
	let (x, y) = (c.val(0), c.val(1));
	if matches!(&x, Val::Num(a) if a.neg && !a.is_zero()) || matches!(x, Val::Inf(true)) {
		return c.invalid();
	}
	if c.nan(2) {
		return;
	}
	match (&x, &y) {
		(Val::Num(a), Val::Inf(neg)) => {
			if is_one(a) {
				c.invalid()
			} else if a.less(&Big::ONE) == *neg {
				c.inf(false)
			} else {
				c.zero(false)
			}
		}
		(Val::Inf(_), Val::Inf(neg)) => {
			if *neg {
				c.zero(false)
			} else {
				c.inf(false)
			}
		}
		(Val::Num(a), Val::Num(b)) if b.is_zero() => {
			if a.is_zero() {
				c.invalid()
			} else {
				one(c)
			}
		}
		(Val::Inf(_), Val::Num(b)) if b.is_zero() => c.invalid(),
		(Val::Num(a), Val::Num(b)) if a.is_zero() => {
			if b.neg {
				c.pole(false)
			} else {
				c.zero(false)
			}
		}
		(_, Val::Num(b)) => power(c, c.val(0), *b),
		_ => {}
	}
}

pub fn pow(c: &mut Call) {
	let quiet = !c.f.is_signaling(c.a[0]) && !c.f.is_signaling(c.a[1]);
	let (x, y) = (c.val(0), c.val(1));
	let x_is_one = matches!(&x, Val::Num(a) if is_one(a));
	let y_is_zero = matches!(&y, Val::Num(b) if b.is_zero());
	if quiet && (x_is_one || y_is_zero) {
		return one(c);
	}
	if c.nan(2) {
		return;
	}
	match (x, y) {
		(Val::Num(a), Val::Inf(neg)) => {
			let a = a.abs();
			if is_one(&a) {
				one(c)
			} else if a.less(&Big::ONE) == neg {
				c.inf(false)
			} else {
				c.zero(false)
			}
		}
		(Val::Inf(_), Val::Inf(neg)) => {
			if neg {
				c.zero(false)
			} else {
				c.inf(false)
			}
		}
		(Val::Num(a), Val::Num(b)) if a.neg && !a.is_zero() && !b.is_integer() => c.invalid(),
		(x, Val::Num(b)) => power(c, x, b),
		_ => {}
	}
}

pub fn compoundn(c: &mut Call) {
	let n = Big::from_i64(c.i);
	let below = |x: &Val| matches!(x, Val::Num(x) if x.neg && Big::ONE.less(&x.abs())) || matches!(x, Val::Inf(true));
	if below(&c.val(0)) {
		return c.invalid();
	}
	if n.is_zero() && !c.f.is_signaling(c.a[0]) {
		return one(c);
	}
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.neg && is_one(&x.abs()) => power(c, Val::Num(Big::ZERO), n),
		Val::Num(x) => c.approx(n.mul(x.ln_1p()).exp()),
		v => power(c, v, n),
	}
}

pub fn rootn(c: &mut Call) {
	let (n, is_odd) = (c.i, c.i & 1 != 0);
	if n == 0 {
		return c.invalid();
	}
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.is_zero() => {
			if n < 0 {
				c.pole(x.neg && is_odd)
			} else {
				c.zero(x.neg && is_odd)
			}
		}
		Val::Num(x) if x.neg && !is_odd => c.invalid(),
		Val::Inf(true) if !is_odd => c.invalid(),
		Val::Num(x) => c.approx(x.abs().ln().div(Big::from_i64(n)).exp().signed(x.neg)),
		Val::Inf(neg) => {
			if n < 0 {
				c.zero(neg)
			} else {
				c.inf(neg)
			}
		}
		Val::Nan => {}
	}
}

pub fn rsqrt(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.is_zero() => c.pole(x.neg),
		Val::Num(x) if !x.neg => c.approx(Big::ONE.div(x.sqrt())),
		Val::Inf(false) => c.zero(false),
		_ => c.invalid(),
	}
}

/// `clog10`: both parts come and go as the first two values. Complex functions
/// leave errno alone.
pub fn clog10(c: &mut Call) {
	let before = errno();
	complex_log10(c);
	set_errno(before);
}

fn complex_log10(c: &mut Call) {
	let tenth = |c: &mut Call, a: Big| c.second(a.div(LN_10));
	let quarter = PI.scale(-2);
	match (c.val(0), c.val(1)) {
		(Val::Inf(x), Val::Inf(y)) => {
			c.inf(false);
			tenth(c, quarter.times(if x { 3 } else { 1 }).signed(y));
		}
		(Val::Inf(_), Val::Nan) | (Val::Nan, Val::Inf(_)) => {
			c.inf(false);
			c.out[1] = c.default_nan();
		}
		(Val::Inf(x), Val::Num(y)) => {
			c.inf(false);
			tenth(c, if x { PI } else { Big::ZERO }.signed(y.neg));
		}
		(Val::Num(_), Val::Inf(y)) => {
			c.inf(false);
			tenth(c, PI.scale(-1).signed(y));
		}
		(Val::Num(x), Val::Num(y)) => {
			if x.is_zero() && y.is_zero() {
				raise(super::DIVBYZERO);
				c.inf(true);
				return tenth(c, if x.neg { PI } else { Big::ZERO }.signed(y.neg));
			}
			// |z|^2 - 1 is exact, so the real part stays good where |z| is near one.
			let (large, small) = if x.abs().less(&y.abs()) { (y, x) } else { (x, y) };
			let t = if (0..=1).contains(&large.e) {
				large.square().sub(Big::ONE).add(small.square()).ln_1p()
			} else {
				large.square().add(small.square()).ln()
			};
			c.approx(t.scale(-1).div(LN_10).pipe(|r| if r.is_zero() { Big::ZERO } else { r }));
			let a = if y.is_zero() { if x.neg { PI } else { Big::ZERO }.signed(y.neg) } else { Big::atan2(y, x) };
			tenth(c, a);
		}
		_ => {
			c.out = [c.default_nan(); 2];
		}
	}
}

// ---- Arithmetic with a narrower result ------------------------------------------

fn sum(c: &mut Call, x: Val, y: Val) {
	match (x, y) {
		(Val::Inf(a), Val::Inf(b)) if a != b => c.invalid(),
		(Val::Inf(a), _) | (_, Val::Inf(a)) => c.inf(a),
		(Val::Num(a), Val::Num(b)) => {
			let r = a.add(b);
			if r.is_zero() {
				// Equal signs keep theirs, otherwise the rounding mode decides.
				let neg = if a.is_zero() && b.is_zero() && a.neg == b.neg { a.neg } else { Mode::current() == Mode::Down };
				return c.zero(neg);
			}
			c.num(r)
		}
		_ => {}
	}
}

fn negated(v: Val) -> Val {
	match v {
		Val::Num(b) => Val::Num(b.neg()),
		Val::Inf(n) => Val::Inf(!n),
		v => v,
	}
}

pub fn add(c: &mut Call) {
	if !c.nan(2) {
		sum(c, c.val(0), c.val(1));
	}
}

pub fn sub(c: &mut Call) {
	if !c.nan(2) {
		sum(c, c.val(0), negated(c.val(1)));
	}
}

/// None: infinity times zero.
fn product(x: Val, y: Val) -> Option<Val> {
	Some(match (x, y) {
		(Val::Inf(a), Val::Inf(b)) => Val::Inf(a != b),
		(Val::Inf(a), Val::Num(b)) | (Val::Num(b), Val::Inf(a)) => {
			if b.is_zero() {
				return None;
			}
			Val::Inf(a != b.neg)
		}
		(Val::Num(a), Val::Num(b)) => Val::Num(a.mul(b)),
		_ => Val::Nan,
	})
}

fn put(c: &mut Call, v: Val) {
	match v {
		Val::Inf(n) => c.inf(n),
		Val::Num(b) => c.num(b),
		Val::Nan => {}
	}
}

pub fn mul(c: &mut Call) {
	if !c.nan(2) {
		match product(c.val(0), c.val(1)) {
			Some(v) => put(c, v),
			None => c.invalid(),
		}
	}
}

/// Observed on glibc: the only one of these that leaves errno alone.
pub fn fma(c: &mut Call) {
	let before = errno();
	fused(c);
	set_errno(before);
}

fn fused(c: &mut Call) {
	if !c.nan(3) {
		match product(c.val(0), c.val(1)) {
			Some(v) => sum(c, v, c.val(2)),
			None => c.invalid(),
		}
	}
}

pub fn div(c: &mut Call) {
	if c.nan(2) {
		return;
	}
	match (c.val(0), c.val(1)) {
		(Val::Inf(_), Val::Inf(_)) => c.invalid(),
		(Val::Inf(a), Val::Num(b)) => c.inf(a != b.neg),
		(Val::Num(a), Val::Inf(b)) => c.zero(a.neg != b),
		(Val::Num(a), Val::Num(b)) => match (a.is_zero(), b.is_zero()) {
			(true, true) => c.invalid(),
			(false, true) => c.pole(a.neg != b.neg),
			_ => c.num(a.div(b)),
		},
		_ => {}
	}
}

pub fn sqrt(c: &mut Call) {
	finite!(c, |x| if x.neg { c.invalid() } else { c.num(x.sqrt()) }, inf(n) => if n { c.invalid() } else { c.inf(false) })
}

// ---- Maximum and minimum --------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Nans {
	/// A NaN is the result.
	Spread,
	/// A number beats a NaN.
	Lose,
	/// The same, but a signaling NaN makes the result NaN.
	LoseUnlessSignaling,
}

fn pick(c: &mut Call, max: bool, by_size: bool, nans: Nans) {
	let f = c.f;
	let [a, b, _] = c.a;
	if f.is_nan(a) || f.is_nan(b) {
		let signaling = f.is_signaling(a) || f.is_signaling(b);
		let both = f.is_nan(a) && f.is_nan(b);
		if both || nans == Nans::Spread || nans == Nans::LoseUnlessSignaling && signaling {
			c.nan(2);
			return;
		}
		if signaling {
			raise(INVALID);
		}
		c.out[0] = if f.is_nan(a) { b } else { a };
		return;
	}
	// Orders -0 below +0.
	let place = |v: u128| if f.is_neg(v) { -(f.size(v) as i128) - 1 } else { f.size(v) as i128 };
	let mut order = place(a).cmp(&place(b));
	if by_size {
		order = f.size(a).cmp(&f.size(b)).then(order);
	}
	c.out[0] = if (order == Ordering::Greater) == max { a } else { b };
}

pub fn fmaximum(c: &mut Call) {
	pick(c, true, false, Nans::Spread)
}
pub fn fminimum(c: &mut Call) {
	pick(c, false, false, Nans::Spread)
}
pub fn fmaximum_mag(c: &mut Call) {
	pick(c, true, true, Nans::Spread)
}
pub fn fminimum_mag(c: &mut Call) {
	pick(c, false, true, Nans::Spread)
}
pub fn fmaximum_num(c: &mut Call) {
	pick(c, true, false, Nans::Lose)
}
pub fn fminimum_num(c: &mut Call) {
	pick(c, false, false, Nans::Lose)
}
pub fn fmaximum_mag_num(c: &mut Call) {
	pick(c, true, true, Nans::Lose)
}
pub fn fminimum_mag_num(c: &mut Call) {
	pick(c, false, true, Nans::Lose)
}
pub fn fmaxmag(c: &mut Call) {
	pick(c, true, true, Nans::LoseUnlessSignaling)
}
pub fn fminmag(c: &mut Call) {
	pick(c, false, true, Nans::LoseUnlessSignaling)
}

// ---- Single steps and integers --------------------------------------------------

fn step(c: &mut Call, up: bool) {
	if c.nan(1) {
		return;
	}
	let (f, v) = (c.f, c.a[0]);
	let (size, neg) = (f.size(v), f.is_neg(v));
	c.out[0] = if size == 0 {
		f.with_sign(1, !up)
	} else if neg == up {
		f.with_sign(size - 1, neg)
	} else {
		f.with_sign((size + 1).min(f.inf()), neg)
	};
}

pub fn nextup(c: &mut Call) {
	step(c, true)
}
pub fn nextdown(c: &mut Call) {
	step(c, false)
}

/// To a whole number; `how` is one of the FP_INT_* values of <math.h>.
fn whole(x: Big, how: c_int) -> Big {
	let t = x.trunc();
	let rest = x.sub(t).abs();
	if rest.is_zero() {
		return t;
	}
	let away = match how {
		0 => !x.neg,
		1 => x.neg,
		2 => false,
		3 => !rest.less(&Big::HALF),
		_ => match rest.cmp(&Big::HALF) {
			Ordering::Equal => odd(&t),
			o => o == Ordering::Greater,
		},
	};
	if away { t.add(Big::ONE.signed(x.neg)) } else { t }.signed(x.neg)
}

pub fn roundeven(c: &mut Call) {
	finite!(c, |x| c.num(whole(x, 4)), inf(n) => c.inf(n))
}

/// Up to glibc 2.42 these returned `intmax_t`, since then a floating value under
/// a new symbol version. musl knows one version of each symbol, so the result
/// goes to both registers and either kind of program finds its own.
fn from_fp(c: &mut Call, signed: bool, exact: bool) {
	let (how, width) = (c.i as c_int, c.j as u32);
	let low = |w: u32| if signed { -1i128 << (w.min(64) - 1) } else { 0 };
	let high = |w: u32| if signed { (1i128 << (w.min(64) - 1)) - 1 } else { (1i128 << w.min(64)) - 1 };
	let r = match c.val(0) {
		_ if width == 0 => None,
		Val::Num(x) => {
			let r = whole(x, how);
			// Wider than any integer type: no limit for the floating result.
			let limit = Big::ONE.scale(width as i64 - signed as i64);
			let fits = if r.neg { r.is_zero() || signed && !limit.less(&r.abs()) } else { r.less(&limit) };
			let size = if r.e > 64 { 1i128 << 64 } else { r.low_bits() as i128 };
			let int = if r.neg { -size } else { size };
			c.int = int.clamp(low(width), high(width)) as i64;
			fits.then_some((x, r))
		}
		Val::Inf(neg) => {
			c.int = if neg { low(width) } else { high(width) } as i64;
			None
		}
		Val::Nan => {
			c.int = if c.f.is_neg(c.a[0]) { low(width) } else { high(width) } as i64;
			None
		}
	};
	match r {
		None => c.invalid(),
		Some((x, r)) => {
			if exact && x.cmp(&r) != Ordering::Equal {
				raise(INEXACT);
			}
			c.num(r);
		}
	}
}

pub fn fromfp(c: &mut Call) {
	from_fp(c, true, false)
}
pub fn fromfpx(c: &mut Call) {
	from_fp(c, true, true)
}
pub fn ufromfp(c: &mut Call) {
	from_fp(c, false, false)
}
pub fn ufromfpx(c: &mut Call) {
	from_fp(c, false, true)
}

/// The exponent, with the special results of `llogb` as in <math.h>.
fn exponent(c: &mut Call, zero: i64, nan: i64) {
	c.int = match c.val(0) {
		Val::Num(x) if !x.is_zero() => return c.int = x.e - 1,
		Val::Num(_) => zero,
		Val::Inf(_) => i64::MAX,
		Val::Nan => nan,
	};
	raise(INVALID);
	set_errno(EDOM);
}

pub fn llogb(c: &mut Call) {
	const LLOGB0: i64 = crate::abi::measured_signed("FP_LLOGB0");
	const LLOGBNAN: i64 = crate::abi::measured_signed("FP_LLOGBNAN");
	exponent(c, LLOGB0, LLOGBNAN)
}

/// `x` scaled into [1, 2).
pub fn significand(c: &mut Call) {
	finite!(c, |x| c.num(x.scale(1 - x.e)), inf(n) => c.inf(n))
}

pub fn scalb(c: &mut Call) {
	if c.nan(2) {
		return;
	}
	match (c.val(0), c.val(1)) {
		(Val::Num(x), Val::Inf(false)) if x.is_zero() => c.invalid(),
		(Val::Inf(_), Val::Inf(true)) => c.invalid(),
		(Val::Num(x), Val::Inf(neg)) => {
			if neg {
				c.zero(x.neg)
			} else {
				c.inf(x.neg)
			}
		}
		(_, Val::Num(n)) if !n.is_integer() => c.invalid(),
		(Val::Num(x), Val::Num(n)) => c.num(if x.is_zero() { x } else { x.scale(n.to_i64().clamp(-1 << 30, 1 << 30)) }),
		(Val::Inf(n), _) => c.inf(n),
		_ => {}
	}
}

// ---- NaNs and order. Arguments behind pointers are in `i` and `j`. --------------

/// # Safety
/// `i` must point to a value of the format.
unsafe fn behind(c: &Call, at: i64) -> u128 {
	// SAFETY: passed on.
	unsafe { c.f.load(at as *const u8) }
}

pub fn getpayload(c: &mut Call) {
	// SAFETY: the function takes a pointer to its argument.
	let v = unsafe { behind(c, c.i) };
	if !c.f.is_nan(v) {
		return c.num(Big::ONE.neg());
	}
	c.num(Big::from_u128(v & (c.f.quiet_bit() - 1)))
}

fn set_payload(c: &mut Call, signaling: bool) {
	let f = c.f;
	let payload = match f.decode(c.a[0]) {
		Val::Num(x) if x.is_integer() && !f.is_neg(c.a[0]) && x.e <= f.p as i64 - 2 => {
			let mut v = 0u128;
			// At most 111 bits, taken in two halves.
			v |= (x.scale(-64).trunc().low_bits() as u128) << 64;
			v |= x.sub(x.scale(-64).trunc().scale(64)).low_bits() as u128;
			Some(v)
		}
		_ => None,
	};
	let v = match payload {
		Some(0) if signaling => None,
		Some(v) => Some(f.inf() | v | if signaling { 0 } else { f.quiet_bit() }),
		None => None,
	};
	c.int = v.is_none() as i64;
	// SAFETY: the first argument is where the result goes.
	unsafe { f.store(c.i as *mut u8, v.unwrap_or(0)) }
}

pub fn setpayload(c: &mut Call) {
	set_payload(c, false)
}
pub fn setpayloadsig(c: &mut Call) {
	set_payload(c, true)
}

pub fn canonicalize(c: &mut Call) {
	let f = c.f;
	// SAFETY: both arguments are pointers to values.
	unsafe {
		if f.explicit {
			// x87's encodings without a leading bit are not canonical.
			let (low, high) = (*(c.j as *const u64), *((c.j + 8) as *const u16) & 0x7fff);
			if (high != 0) != (low >> 63 != 0) {
				raise(if high != 0 { INVALID } else { 0 });
				c.int = 1;
				return;
			}
		}
		let v = behind(c, c.j);
		if f.is_signaling(v) {
			raise(INVALID);
			return f.store(c.i as *mut u8, v | f.quiet_bit());
		}
		f.store(c.i as *mut u8, v);
	}
}

fn in_order(c: &mut Call, sizes: bool) {
	// SAFETY: both arguments are pointers to values.
	let (a, b) = unsafe { (behind(c, c.i), behind(c, c.j)) };
	let f = c.f;
	let place = |v: u128| if !sizes && f.is_neg(v) { -(f.size(v) as i128) - 1 } else { f.size(v) as i128 };
	c.int = (place(a) <= place(b)) as i64;
}

pub fn totalorder(c: &mut Call) {
	in_order(c, false)
}
pub fn totalordermag(c: &mut Call) {
	in_order(c, true)
}

pub fn issignaling(c: &mut Call) {
	c.int = c.f.is_signaling(c.a[0]) as i64;
}

pub fn iseqsig(c: &mut Call) {
	c.int = match (c.val(0), c.val(1)) {
		(Val::Nan, _) | (_, Val::Nan) => {
			raise(INVALID);
			set_errno(EDOM);
			0
		}
		(Val::Inf(a), Val::Inf(b)) => (a == b) as i64,
		(Val::Num(a), Val::Num(b)) => (a.cmp(&b) == Ordering::Equal) as i64,
		_ => 0,
	};
}

// ---- Hyperbolic functions -------------------------------------------------------

pub fn sinh(c: &mut Call) {
	finite!(c, |x| c.approx(x.sinh()), inf(n) => c.inf(n))
}
pub fn cosh(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) => c.approx(x.cosh()),
		_ => c.inf(false),
	}
}
pub fn tanh(c: &mut Call) {
	finite!(c, |x| c.approx(x.tanh()), inf(n) => c.num(Big::ONE.signed(n)))
}
pub fn asinh(c: &mut Call) {
	finite!(c, |x| c.approx(x.asinh()), inf(n) => c.inf(n))
}
pub fn acosh(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if !x.less(&Big::ONE) => c.approx(x.acosh()),
		Val::Inf(false) => c.inf(false),
		_ => c.invalid(),
	}
}
pub fn atanh(c: &mut Call) {
	finite!(c, |x| {
		match x.abs().cmp(&Big::ONE) {
			Ordering::Less => c.approx(x.atanh()),
			Ordering::Equal => c.pole(x.neg),
			Ordering::Greater => c.invalid(),
		}
	}, inf(_n) => c.invalid())
}

// ---- Gamma, error and Bessel functions ------------------------------------------

/// -1 where gamma is negative, else 1.
fn gamma_sign(x: &Big) -> c_int {
	if x.neg && (x.is_zero() || !x.is_integer() && x.trunc().low_bits() & 1 == 0) { -1 } else { 1 }
}

pub fn lgamma_sign(v: &Val) -> c_int {
	match v {
		Val::Num(x) => gamma_sign(x),
		_ => 1,
	}
}

fn lgamma_to(c: &mut Call, sign: *mut c_int) {
	// SAFETY: the caller's variable, or musl's signgam.
	unsafe { *sign = lgamma_sign(&c.val(0)) };
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.is_zero() || x.neg && x.is_integer() => c.pole(false),
		Val::Num(x) => {
			// The two exact zeros.
			if is_one(&x) || x.cmp(&Big::TWO) == Ordering::Equal { c.zero(false) } else { c.approx(x.ln_gamma()) }
		}
		_ => c.inf(false),
	}
}

pub fn lgamma(c: &mut Call) {
	lgamma_to(c, &raw mut crate::musl::signgam)
}
pub fn lgamma_r(c: &mut Call) {
	lgamma_to(c, c.i as *mut c_int)
}

pub fn tgamma(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) if x.is_zero() => c.pole(x.neg),
		Val::Num(x) if !(x.neg && x.is_integer()) => c.approx(x.gamma()),
		Val::Inf(false) => c.inf(false),
		_ => c.invalid(),
	}
}

/// What tgammal called under -ffast-math. Observed on glibc: the size of the
/// result, and -1 for a negative one, else 1 or 0.
pub fn gamma_r(c: &mut Call) {
	tgamma(c);
	let neg = c.to.is_neg(c.out[0]);
	// SAFETY: the second argument is the address for the sign.
	unsafe { *(c.i as *mut c_int) = if neg { -1 } else { c.f.is_neg(c.a[0]) as c_int } };
	c.out[0] = c.to.size(c.out[0]);
}

pub fn erf(c: &mut Call) {
	finite!(c, |x| c.approx(x.erf()), inf(n) => c.num(Big::ONE.signed(n)))
}
pub fn erfc(c: &mut Call) {
	if c.nan(1) {
		return;
	}
	match c.val(0) {
		Val::Num(x) => c.approx(x.erfc()),
		Val::Inf(true) => c.num(Big::TWO),
		_ => c.zero(false),
	}
}

fn bessel_j(c: &mut Call, n: i32) {
	if c.nan(1) {
		return;
	}
	let is_odd = n & 1 != 0;
	// J(-n)(x) = J(n)(-x) = (-1)^n J(n)(x)
	match c.val(0) {
		Val::Num(x) if x.is_zero() => {
			if n == 0 {
				one(c)
			} else {
				c.zero(x.neg != (n < 0) && is_odd)
			}
		}
		Val::Num(x) => {
			let r = x.abs().bessel_j(n.unsigned_abs() as u64);
			let flip = is_odd && x.neg != (n < 0);
			c.approx(if flip { r.neg() } else { r })
		}
		Val::Inf(neg) => c.zero(is_odd && neg != (n < 0)),
		Val::Nan => {}
	}
}

fn bessel_y(c: &mut Call, n: i32) {
	if c.nan(1) {
		return;
	}
	let flip = n < 0 && n & 1 != 0;
	match c.val(0) {
		Val::Num(x) if x.is_zero() => c.pole(!flip),
		Val::Num(x) if !x.neg => {
			let r = x.bessel_y(n.unsigned_abs() as u64);
			c.approx(if flip { r.neg() } else { r })
		}
		Val::Inf(false) => c.zero(false),
		_ => c.invalid(),
	}
}

pub fn j0(c: &mut Call) {
	bessel_j(c, 0)
}
pub fn j1(c: &mut Call) {
	bessel_j(c, 1)
}
pub fn jn(c: &mut Call) {
	bessel_j(c, c.i as i32)
}
pub fn y0(c: &mut Call) {
	bessel_y(c, 0)
}
pub fn y1(c: &mut Call) {
	bessel_y(c, 1)
}
pub fn yn(c: &mut Call) {
	bessel_y(c, c.i as i32)
}

// ---- The rest of <math.h>, for _Float128 where long double is shorter ------------

#[cfg(target_arch = "x86_64")]
pub use only_quad::*;

#[cfg(target_arch = "x86_64")]
mod only_quad {
	use super::super::ERANGE;
	use super::*;

	pub fn exp2(c: &mut Call) {
		exp_with(c, |x| x.mul(LN_2).exp())
	}
	pub fn sin(c: &mut Call) {
		finite!(c, |x| c.approx(x.sin_cos().0), inf(_n) => c.invalid())
	}
	pub fn cos(c: &mut Call) {
		if c.nan(1) {
			return;
		}
		match c.val(0) {
			Val::Num(x) => c.approx(x.sin_cos().1),
			_ => c.invalid(),
		}
	}
	/// `void sincos(x, *sin, *cos)`
	pub fn sincos(c: &mut Call) {
		sin(c);
		let s = c.out[0];
		cos(c);
		// SAFETY: the two pointers are writable by contract.
		unsafe {
			c.to.store(c.i as *mut u8, s);
			c.to.store(c.j as *mut u8, c.out[0]);
		}
	}
	pub fn tan(c: &mut Call) {
		finite!(c, |x| {
			let (s, k) = x.sin_cos();
			c.approx(s.div(k))
		}, inf(_n) => c.invalid())
	}
	pub fn acos(c: &mut Call) {
		acos_over(c, None)
	}
	pub fn asin(c: &mut Call) {
		asin_over(c, None)
	}
	pub fn atan(c: &mut Call) {
		atan_over(c, None)
	}
	pub fn atan2(c: &mut Call) {
		atan2_over(c, None)
	}
	pub fn cbrt(c: &mut Call) {
		finite!(c, |x| c.approx(x.abs().ln().over(3).exp().signed(x.neg)), inf(n) => c.inf(n))
	}
	pub fn hypot(c: &mut Call) {
		let f = c.f;
		let quiet = !f.is_signaling(c.a[0]) && !f.is_signaling(c.a[1]);
		if quiet && (f.size(c.a[0]) == f.inf() || f.size(c.a[1]) == f.inf()) {
			return c.inf(false);
		}
		if c.nan(2) {
			return;
		}
		if let (Val::Num(x), Val::Num(y)) = (c.val(0), c.val(1)) {
			c.num(x.square().add(y.square()).sqrt().signed(false))
		}
	}

	/// `x - n y` for the quotient cut off, or rounded to nearest; and `n`.
	fn reduce(x: Big, y: Big, nearest: bool) -> (Big, u64) {
		let (mut r, y) = (x.abs(), y.abs());
		let mut n = 0u64;
		if y.less(&r) || r.cmp(&y) == Ordering::Equal {
			for shift in (0..=r.e - y.e).rev() {
				let part = y.scale(shift);
				n <<= 1;
				if !r.less(&part) {
					r = r.sub(part);
					n |= 1;
				}
			}
		}
		if nearest {
			let over = r.scale(1).cmp(&y);
			if over == Ordering::Greater || over == Ordering::Equal && n & 1 != 0 {
				r = r.sub(y);
				n = n.wrapping_add(1);
			}
		}
		(if r.is_zero() { Big::ZERO.signed(x.neg) } else { r.signed(r.neg != x.neg) }, n)
	}

	fn remainder_with(c: &mut Call, nearest: bool) -> u64 {
		if c.nan(2) {
			return 0;
		}
		match (c.val(0), c.val(1)) {
			(Val::Num(x), Val::Num(y)) if !y.is_zero() => {
				let (r, n) = reduce(x, y, nearest);
				c.num(r);
				return if x.neg != y.neg { (n & 7).wrapping_neg() } else { n & 7 };
			}
			(Val::Num(_), Val::Inf(_)) => c.out[0] = c.a[0],
			_ => c.invalid(),
		}
		0
	}
	pub fn fmod(c: &mut Call) {
		remainder_with(c, false);
	}
	pub fn remainder(c: &mut Call) {
		remainder_with(c, true);
	}
	pub fn remquo(c: &mut Call) {
		let n = remainder_with(c, true);
		// SAFETY: the third argument is writable by contract.
		unsafe { *(c.i as *mut c_int) = n as c_int };
	}

	fn whole_with(c: &mut Call, how: c_int) {
		finite!(c, |x| c.num(whole(x, how)), inf(n) => c.inf(n))
	}
	pub fn ceil(c: &mut Call) {
		whole_with(c, 0)
	}
	pub fn floor(c: &mut Call) {
		whole_with(c, 1)
	}
	pub fn trunc(c: &mut Call) {
		whole_with(c, 2)
	}
	pub fn round(c: &mut Call) {
		whole_with(c, 3)
	}
	fn current() -> c_int {
		match Mode::current() {
			Mode::Up => 0,
			Mode::Down => 1,
			Mode::Zero => 2,
			Mode::Near => 4,
		}
	}
	pub fn nearbyint(c: &mut Call) {
		whole_with(c, current())
	}
	pub fn rint(c: &mut Call) {
		whole_with(c, current());
		if c.out[0] != c.a[0] && !c.f.is_nan(c.a[0]) {
			raise(INEXACT);
		}
	}
	fn to_int(c: &mut Call, how: c_int, inexact: bool) {
		let r = match c.val(0) {
			Val::Num(x) => {
				let r = whole(x, how);
				if inexact && r.cmp(&x) != Ordering::Equal {
					raise(INEXACT);
				}
				r
			}
			_ => Big::ONE.scale(100),
		};
		c.int = r.to_i64();
		if r.e > 63 && !(r.neg && r.cmp(&Big::from_i64(i64::MIN)) == Ordering::Equal) {
			raise(INVALID);
			c.int = i64::MIN;
		}
	}
	pub fn lrint(c: &mut Call) {
		to_int(c, current(), true)
	}
	pub fn lround(c: &mut Call) {
		to_int(c, 3, false)
	}

	pub fn frexp(c: &mut Call) {
		let mut e = 0;
		finite!(c, |x| {
			e = x.e as c_int;
			c.num(x.scale(-x.e))
		}, inf(n) => c.inf(n));
		// SAFETY: the second argument is writable by contract.
		unsafe { *(c.i as *mut c_int) = e };
	}
	pub fn scalbln(c: &mut Call) {
		finite!(c, |x| c.num(x.scale(c.i.clamp(-1 << 30, 1 << 30))), inf(n) => c.inf(n))
	}
	pub fn scalbn(c: &mut Call) {
		c.i = c.i as c_int as i64;
		scalbln(c)
	}
	pub fn modf(c: &mut Call) {
		let v = c.a[0];
		if c.nan(1) {
			c.a[0] = c.out[0];
		}
		let whole_part = match c.val(0) {
			Val::Num(x) => {
				c.num(x.sub(x.trunc()).signed(x.neg));
				c.f.round(x.trunc(), Mode::Zero).0
			}
			Val::Inf(neg) => {
				c.zero(neg);
				v
			}
			Val::Nan => c.out[0],
		};
		// SAFETY: the second argument is writable by contract.
		unsafe { c.f.store(c.i as *mut u8, whole_part) };
	}
	pub fn logb(c: &mut Call) {
		if c.nan(1) {
			return;
		}
		match c.val(0) {
			Val::Num(x) if x.is_zero() => c.pole(true),
			Val::Num(x) => c.num(Big::from_i64(x.e - 1)),
			_ => c.inf(false),
		}
	}
	pub fn ilogb(c: &mut Call) {
		const ILOGB0: i64 = crate::abi::measured_signed("FP_ILOGB0");
		const ILOGBNAN: i64 = crate::abi::measured_signed("FP_ILOGBNAN");
		exponent(c, ILOGB0, ILOGBNAN);
		c.int = c.int.min(c_int::MAX as i64);
	}
	pub fn fabs(c: &mut Call) {
		c.out[0] = c.f.size(c.a[0]);
	}
	pub fn copysign(c: &mut Call) {
		c.out[0] = c.f.with_sign(c.f.size(c.a[0]), c.f.is_neg(c.a[1]));
	}
	pub fn fdim(c: &mut Call) {
		if c.nan(2) {
			return;
		}
		match (c.val(0), c.val(1)) {
			(Val::Num(x), Val::Num(y)) if !y.less(&x) => c.zero(false),
			(Val::Inf(a), Val::Inf(b)) if a == b => c.zero(false),
			(Val::Inf(true), _) | (_, Val::Inf(false)) => c.zero(false),
			(x, y) => sum(c, x, negated(y)),
		}
	}
	pub fn fmax(c: &mut Call) {
		pick(c, true, false, Nans::LoseUnlessSignaling)
	}
	pub fn fmin(c: &mut Call) {
		pick(c, false, false, Nans::LoseUnlessSignaling)
	}
	pub fn nextafter(c: &mut Call) {
		if c.nan(2) {
			return;
		}
		let f = c.f;
		let place = |v: u128| if f.is_neg(v) { -(f.size(v) as i128) } else { f.size(v) as i128 };
		match place(c.a[0]).cmp(&place(c.a[1])) {
			Ordering::Equal => return c.out[0] = c.a[1],
			o => step(c, o == Ordering::Less),
		}
		let r = f.size(c.out[0]);
		if r == f.inf() {
			raise(super::super::OVERFLOW | INEXACT);
			set_errno(ERANGE);
		} else if r < 1 << (f.p - 1) {
			raise(super::super::UNDERFLOW | INEXACT);
			set_errno(ERANGE);
		}
	}
	/// `nan("digits")`
	pub fn nan(c: &mut Call) {
		// SAFETY: the argument is a C string; as strtoull would read it.
		let v = unsafe {
			let mut end = core::ptr::null_mut();
			let s = c.i as *const core::ffi::c_char;
			let v = crate::musl::strtoul(s, &mut end, 0);
			if *end == 0 { v as u128 } else { 0 }
		};
		c.out[0] = c.to.inf() | c.to.quiet_bit() | v & (c.to.quiet_bit() - 1);
	}
	pub fn isinf(c: &mut Call) {
		let inf = c.f.size(c.a[0]) == c.f.inf();
		c.int = if inf { 1 - 2 * c.f.is_neg(c.a[0]) as i64 } else { 0 };
	}
	pub fn isnan(c: &mut Call) {
		c.int = c.f.is_nan(c.a[0]) as i64;
	}
	pub fn finite(c: &mut Call) {
		c.int = (c.f.size(c.a[0]) < c.f.inf()) as i64;
	}
	pub fn signbit(c: &mut Call) {
		c.int = c.f.is_neg(c.a[0]) as i64;
	}
	/// FP_NAN 0, FP_INFINITE 1, FP_ZERO 2, FP_SUBNORMAL 3, FP_NORMAL 4
	pub fn fpclassify(c: &mut Call) {
		let size = c.f.size(c.a[0]);
		c.int = match size {
			0 => 2,
			_ if size > c.f.inf() => 0,
			_ if size == c.f.inf() => 1,
			_ if size < 1 << (c.f.p - 1) => 3,
			_ => 4,
		};
	}
}

//! The exported names. Each is a few instructions that put the arguments into
//! memory, call `run` and load the result, whatever the types are.

#[cfg(target_arch = "x86_64")]
use super::QUAD;
use super::ops;
use super::{Call, F32, F64, Format, LONG};

type Op = fn(&mut Call);
/// One argument or result: an SSE or vector register, or an x87 value.
type Slot = [u64; 2];

/// # Safety
/// `a` must have three readable slots, `out` two writable ones, and the integers
/// must be what the function documents.
#[inline(never)]
unsafe fn run(op: Op, f: &'static Format, to: &'static Format, a: *const Slot, out: *mut Slot, i: i64, j: i64) -> i64 {
	// SAFETY: slots are 16 bytes, enough for every format.
	unsafe {
		let mask = |v: u128| if f.p == 24 { v & 0xffff_ffff } else { v };
		let arg = |n: usize| mask(f.load(a.add(n).cast()));
		let mut c = Call { f, to, a: [arg(0), arg(1), arg(2)], i, j, out: [0; 2], int: 0 };
		op(&mut c);
		to.store(out.cast(), c.out[0]);
		to.store(out.add(1).cast(), c.out[1]);
		c.int
	}
}

/// Arguments and results in vector registers, integers in general ones. The
/// integer result stays where `run` left it.
macro_rules! vector {
	($name:ident, $op:path, $f:ident => $to:ident) => {
		vector! { $name, $op, $f => $to, "" }
	};
	($name:ident, $op:path, $f:ident => $to:ident, $load:literal) => {
		const _: () = {
			unsafe extern "C" fn imp(a: *const Slot, out: *mut Slot, i: i64, j: i64) -> i64 {
				// SAFETY: the code below passes such slots.
				unsafe { run($op, &$f, &$to, a, out, i, j) }
			}
			#[unsafe(no_mangle)]
			#[unsafe(naked)]
			unsafe extern "C" fn $name() {
				#[cfg(target_arch = "aarch64")]
				core::arch::naked_asm!(
					"stp x29, x30, [sp, #-96]!",
					"stp q0, q1, [sp, #16]",
					"str q2, [sp, #48]",
					"mov x3, x1",
					"mov x2, x0",
					"add x0, sp, #16",
					"add x1, sp, #64",
					"bl {f}",
					"ldp q0, q1, [sp, #64]",
					"ldp x29, x30, [sp], #96",
					concat!("ret", $load),
					f = sym imp
				);
				#[cfg(target_arch = "x86_64")]
				core::arch::naked_asm!(
					"sub $88, %rsp",
					"movups %xmm0, (%rsp)",
					"movups %xmm1, 16(%rsp)",
					"movups %xmm2, 32(%rsp)",
					"mov %rsi, %rcx",
					"mov %rdi, %rdx",
					"mov %rsp, %rdi",
					"lea 48(%rsp), %rsi",
					"call {f}",
					"movups 48(%rsp), %xmm0",
					"movups 64(%rsp), %xmm1",
					$load,
					"add $88, %rsp",
					"ret",
					f = sym imp,
					options(att_syntax)
				);
			}
		};
	};
}

/// `long double` arguments. arm64 passes them like any vector; x86 on the stack.
#[cfg(target_arch = "aarch64")]
macro_rules! long {
	($name:ident, $op:path, $f:ident => $to:ident $(, $load:tt)?) => {
		vector! { $name, $op, $f => $to }
	};
}
#[cfg(target_arch = "x86_64")]
macro_rules! long {
	($name:ident, $op:path, LONG => LONG) => {
		long! { @ $name, $op, LONG, "fldt (%rsp)" }
	};
	// Returns two values, the first on top.
	($name:ident, $op:path, LONG => LONG, pair) => {
		long! { @ $name, $op, LONG, "fldt 16(%rsp)\nfldt (%rsp)" }
	};
	// Returns no floating value.
	($name:ident, $op:path, LONG => LONG, int) => {
		long! { @ $name, $op, LONG, "" }
	};
	($name:ident, $op:path, LONG => $to:ident) => {
		long! { @ $name, $op, $to, "movups (%rsp), %xmm0" }
	};
	(@ $name:ident, $op:path, $to:ident, $load:literal) => {
		const _: () = {
			unsafe extern "C" fn imp(a: *const Slot, out: *mut Slot, i: i64, j: i64) -> i64 {
				// SAFETY: the code below passes such slots. A function with fewer
				// arguments reads on into its caller's frame, which is mapped.
				unsafe { run($op, &LONG, &$to, a, out, i, j) }
			}
			#[unsafe(no_mangle)]
			#[unsafe(naked)]
			unsafe extern "C" fn $name() {
				core::arch::naked_asm!(
					"sub $40, %rsp",
					"mov %rsi, %rcx",
					"mov %rdi, %rdx",
					"lea 48(%rsp), %rdi",
					"mov %rsp, %rsi",
					"call {f}",
					$load,
					"add $40, %rsp",
					"ret",
					f = sym imp,
					options(att_syntax)
				);
			}
		};
	};
}

/// The names for double, float, long double and, where that is another type,
/// _Float128.
macro_rules! family {
	($($op:ident: $d:ident $f:ident $l:ident $q:ident $($int:ident)?;)*) => {$(
		vector! { $d, ops::$op, F64 => F64 }
		vector! { $f, ops::$op, F32 => F32 }
		long! { $l, ops::$op, LONG => LONG $(, $int)? }
		#[cfg(target_arch = "x86_64")]
		vector! { $q, ops::$op, QUAD => QUAD }
	)*};
}

family! {
	acospi: acospi acospif acospil acospif128;
	asinpi: asinpi asinpif asinpil asinpif128;
	atanpi: atanpi atanpif atanpil atanpif128;
	atan2pi: atan2pi atan2pif atan2pil atan2pif128;
	sinpi: sinpi sinpif sinpil sinpif128;
	cospi: cospi cospif cospil cospif128;
	tanpi: tanpi tanpif tanpil tanpif128;
	exp2m1: exp2m1 exp2m1f exp2m1l exp2m1f128;
	exp10m1: exp10m1 exp10m1f exp10m1l exp10m1f128;
	log2p1: log2p1 log2p1f log2p1l log2p1f128;
	log10p1: log10p1 log10p1f log10p1l log10p1f128;
	powr: powr powrf powrl powrf128;
	pown: pown pownf pownl pownf128;
	rootn: rootn rootnf rootnl rootnf128;
	compoundn: compoundn compoundnf compoundnl compoundnf128;
	rsqrt: rsqrt rsqrtf rsqrtl rsqrtf128;
	fmaximum: fmaximum fmaximumf fmaximuml fmaximumf128;
	fminimum: fminimum fminimumf fminimuml fminimumf128;
	fmaximum_mag: fmaximum_mag fmaximum_magf fmaximum_magl fmaximum_magf128;
	fminimum_mag: fminimum_mag fminimum_magf fminimum_magl fminimum_magf128;
	fmaximum_num: fmaximum_num fmaximum_numf fmaximum_numl fmaximum_numf128;
	fminimum_num: fminimum_num fminimum_numf fminimum_numl fminimum_numf128;
	fmaximum_mag_num: fmaximum_mag_num fmaximum_mag_numf fmaximum_mag_numl fmaximum_mag_numf128;
	fminimum_mag_num: fminimum_mag_num fminimum_mag_numf fminimum_mag_numl fminimum_mag_numf128;
	fmaxmag: fmaxmag fmaxmagf fmaxmagl fmaxmagf128;
	fminmag: fminmag fminmagf fminmagl fminmagf128;
	nextup: nextup nextupf nextupl nextupf128;
	nextdown: nextdown nextdownf nextdownl nextdownf128;
	roundeven: roundeven roundevenf roundevenl roundevenf128;
	fromfp: fromfp fromfpf fromfpl fromfpf128;
	fromfpx: fromfpx fromfpxf fromfpxl fromfpxf128;
	ufromfp: ufromfp ufromfpf ufromfpl ufromfpf128;
	ufromfpx: ufromfpx ufromfpxf ufromfpxl ufromfpxf128;
	getpayload: getpayload getpayloadf getpayloadl getpayloadf128;
	setpayload: setpayload setpayloadf setpayloadl setpayloadf128 int;
	setpayloadsig: setpayloadsig setpayloadsigf setpayloadsigl setpayloadsigf128 int;
	canonicalize: canonicalize canonicalizef canonicalizel canonicalizef128 int;
	totalorder: totalorder totalorderf totalorderl totalorderf128 int;
	totalordermag: totalordermag totalordermagf totalordermagl totalordermagf128 int;
	llogb: llogb llogbf llogbl llogbf128 int;
	issignaling: __issignaling __issignalingf __issignalingl __issignalingf128 int;
	iseqsig: __iseqsig __iseqsigf __iseqsigl __iseqsigf128 int;
}

/// Sums, products and so on, rounded once to a narrower type.
macro_rules! narrow {
	($($op:ident: $df:ident $lf:ident $ld:ident $dd:ident $ql:ident $qf:ident $qx:ident $qd:ident;)*) => {$(
		vector! { $df, ops::$op, F64 => F32 }
		long! { $lf, ops::$op, LONG => F32 }
		long! { $ld, ops::$op, LONG => F64 }
		vector! { $dd, ops::$op, F64 => F64 }
		#[cfg(target_arch = "aarch64")]
		vector! { $ql, ops::$op, LONG => LONG }
		#[cfg(target_arch = "x86_64")]
		vector! { $ql, ops::$op, QUAD => LONG, "fldt 48(%rsp)" }
		#[cfg(target_arch = "x86_64")]
		vector! { $qf, ops::$op, QUAD => F32 }
		#[cfg(target_arch = "x86_64")]
		vector! { $qx, ops::$op, QUAD => F64 }
		#[cfg(target_arch = "x86_64")]
		vector! { $qd, ops::$op, QUAD => F64 }
	)*};
}

narrow! {
	add: fadd faddl daddl f32xaddf64 f64xaddf128 f32addf128 f32xaddf128 f64addf128;
	sub: fsub fsubl dsubl f32xsubf64 f64xsubf128 f32subf128 f32xsubf128 f64subf128;
	mul: fmul fmull dmull f32xmulf64 f64xmulf128 f32mulf128 f32xmulf128 f64mulf128;
	div: fdiv fdivl ddivl f32xdivf64 f64xdivf128 f32divf128 f32xdivf128 f64divf128;
	fma: ffma ffmal dfmal f32xfmaf64 f64xfmaf128 f32fmaf128 f32xfmaf128 f64fmaf128;
	sqrt: fsqrt fsqrtl dsqrtl f32xsqrtf64 f64xsqrtf128 f32sqrtf128 f32xsqrtf128 f64sqrtf128;
}

// ---- long double only -----------------------------------------------------------

macro_rules! longs {
	($($op:ident: $($l:ident)*;)*) => {$($(
		long! { $l, ops::$op, LONG => LONG }
	)*)*};
}

longs! {
	significand: significandl;
	scalb: scalbl __scalbl_finite;
	gamma_r: __gammal_r_finite;
	j0: j0l __j0l_finite;
	j1: j1l __j1l_finite;
	jn: jnl __jnl_finite;
	y0: y0l __y0l_finite;
	y1: y1l __y1l_finite;
	yn: ynl __ynl_finite;
}

// musl's versions of these only have the precision of double where long double
// has 113 bits; on x86 they are fine.
#[cfg(target_arch = "aarch64")]
longs! {
	exp: expl;
	expm1: expm1l;
	exp10: exp10l;
	log: logl;
	log2: log2l;
	log10: log10l;
	log1p: log1pl;
	pow: powl;
	sinh: sinhl;
	cosh: coshl;
	tanh: tanhl;
	asinh: asinhl;
	acosh: acoshl;
	atanh: atanhl;
	lgamma: lgammal;
	lgamma_r: lgammal_r;
	tgamma: tgammal;
	erf: erfl;
	erfc: erfcl;
}

// ---- Complex --------------------------------------------------------------------

#[cfg(target_arch = "aarch64")]
vector! { clog10f, ops::clog10, F32 => F32 }
vector! { clog10, ops::clog10, F64 => F64 }
long! { clog10l, ops::clog10, LONG => LONG, pair }

/// x86 passes both halves of a complex float in one register.
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
unsafe extern "C" fn clog10f(z: f64) -> f64 {
	let v = z.to_bits();
	let (a, mut out) = ([[v & 0xffff_ffff, 0], [v >> 32, 0], [0, 0]], [[0u64; 2]; 2]);
	// SAFETY: three slots and two.
	unsafe { run(ops::clog10, &F32, &F32, a.as_ptr(), out.as_mut_ptr(), 0, 0) };
	f64::from_bits((out[0][0] & 0xffff_ffff) | (out[1][0] << 32))
}

/// And complex _Float128 in memory, the result where the caller says.
#[cfg(target_arch = "x86_64")]
#[allow(improper_ctypes_definitions)]
#[unsafe(no_mangle)]
unsafe extern "C" fn clog10f128(out: *mut [Slot; 2], z: [Slot; 2]) -> *mut [Slot; 2] {
	let a = [z[0], z[1], [0; 2]];
	// SAFETY: as above; `out` is the caller's space for the result.
	unsafe { run(ops::clog10, &QUAD, &QUAD, a.as_ptr(), out.cast(), 0, 0) };
	out
}

/// Whether the bits are a value the processor would produce itself: the top bit
/// of the fraction is written out in this format and must fit the exponent.
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
#[unsafe(naked)]
unsafe extern "C" fn __iscanonicall() {
	core::arch::naked_asm!(
		"movzwl 16(%rsp), %ecx",
		"and $0x7fff, %ecx",
		"setnz %cl",
		"mov 8(%rsp), %rax",
		"shr $63, %rax",
		"cmp %cl, %al",
		"sete %al",
		"movzbl %al, %eax",
		"ret",
		options(att_syntax)
	);
}

// ---- _Float128 on x86, where long double is shorter -----------------------------

#[cfg(target_arch = "x86_64")]
macro_rules! quads {
	($($op:ident: $($q:ident)*;)*) => {$($(
		vector! { $q, ops::$op, QUAD => QUAD }
	)*)*};
}

#[cfg(target_arch = "x86_64")]
quads! {
	exp: expf128;
	expm1: expm1f128;
	exp10: exp10f128;
	log: logf128;
	log2: log2f128;
	log10: log10f128;
	log1p: log1pf128;
	pow: powf128;
	sinh: sinhf128;
	cosh: coshf128;
	tanh: tanhf128;
	asinh: asinhf128;
	acosh: acoshf128;
	atanh: atanhf128;
	lgamma: lgammaf128;
	lgamma_r: lgammaf128_r;
	tgamma: tgammaf128;
	erf: erff128;
	erfc: erfcf128;
	exp2: exp2f128;
	sin: sinf128;
	cos: cosf128;
	sincos: sincosf128;
	tan: tanf128;
	asin: asinf128;
	acos: acosf128;
	atan: atanf128;
	atan2: atan2f128;
	cbrt: cbrtf128;
	hypot: hypotf128;
	sqrt: sqrtf128;
	fma: fmaf128;
	fmod: fmodf128;
	remainder: remainderf128;
	remquo: remquof128;
	ceil: ceilf128;
	floor: floorf128;
	trunc: truncf128;
	round: roundf128;
	rint: rintf128;
	nearbyint: nearbyintf128;
	frexp: frexpf128;
	scalbln: scalblnf128;
	scalbn: scalbnf128 ldexpf128;
	modf: modff128;
	logb: logbf128;
	ilogb: ilogbf128;
	fabs: fabsf128;
	copysign: copysignf128;
	fdim: fdimf128;
	fmax: fmaxf128;
	fmin: fminf128;
	nextafter: nextafterf128;
	nan: nanf128;
	j0: j0f128;
	j1: j1f128;
	jn: jnf128;
	y0: y0f128;
	y1: y1f128;
	yn: ynf128;
	lrint: lrintf128 llrintf128;
	lround: lroundf128 llroundf128;
	isinf: __isinff128;
	isnan: __isnanf128;
	finite: __finitef128;
	signbit: __signbitf128;
	fpclassify: __fpclassifyf128;
}

// cflags: -lm -fno-builtin
// Arithmetic that rounds once to a narrower type.
#include "all_types.h"
// Two roundings would lose the last bit of this sum: 1 + 2^-24 + tiny.
#define ADD(n, R, A, want) SAME_(n, R, 0, CALL(R (*)(A, A), n)((A)1 + (A)0x1p-24, (A)0x1p-50), want)
#define EXACT(n, R, A, x, y, want) SAME_(n, R, 0, CALL(R (*)(A, A), n)(x, y), want)
#define REST(R, A, sub, mul, div, fma, sqrt)                       \
	EXACT(sub, R, A, 5.5, 7.25, -1.75)                             \
	EXACT(mul, R, A, -1.5, 2.5, -3.75)                             \
	EXACT(div, R, A, 1, 3, (R)((A)1 / 3))                          \
	SAME_(fma, R, 0, CALL(R (*)(A, A, A), fma)(1.5, 2.5, -4), -0.25) \
	SAME_(sqrt, R, 0, CALL(R (*)(A), sqrt)(2.25), 1.5)
typedef double D;
typedef long double L;
int main(void) {
	float up = 1 + FLT_EPSILON;
	ADD(fadd, float, D, up) ADD(faddl, float, L, up) ADD(f32addf32x, float, D, up) ADD(f32addf64, float, D, up)
	ADD(f32addf64x, float, _Float64x, up) ADD(f32addf128, float, Q, up)
	EXACT(daddl, D, L, 0.5, 0.25, 0.75) EXACT(f32xaddf64, D, D, 0.5, 0.25, 0.75) EXACT(f32xaddf64x, D, _Float64x, 0.5, 0.25, 0.75)
	EXACT(f32xaddf128, D, Q, 0.5, 0.25, 0.75) EXACT(f64addf64x, D, _Float64x, 0.5, 0.25, 0.75) EXACT(f64addf128, D, Q, 0.5, 0.25, 0.75)
	EXACT(f64xaddf128, _Float64x, Q, 0.5, 0.25, 0.75)

	REST(float, D, fsub, fmul, fdiv, ffma, fsqrt)
	REST(float, L, fsubl, fmull, fdivl, ffmal, fsqrtl)
	REST(D, L, dsubl, dmull, ddivl, dfmal, dsqrtl)
	REST(float, D, f32subf32x, f32mulf32x, f32divf32x, f32fmaf32x, f32sqrtf32x)
	REST(float, D, f32subf64, f32mulf64, f32divf64, f32fmaf64, f32sqrtf64)
	REST(float, _Float64x, f32subf64x, f32mulf64x, f32divf64x, f32fmaf64x, f32sqrtf64x)
	REST(float, Q, f32subf128, f32mulf128, f32divf128, f32fmaf128, f32sqrtf128)
	REST(D, D, f32xsubf64, f32xmulf64, f32xdivf64, f32xfmaf64, f32xsqrtf64)
	REST(D, _Float64x, f32xsubf64x, f32xmulf64x, f32xdivf64x, f32xfmaf64x, f32xsqrtf64x)
	REST(D, Q, f32xsubf128, f32xmulf128, f32xdivf128, f32xfmaf128, f32xsqrtf128)
	REST(D, _Float64x, f64subf64x, f64mulf64x, f64divf64x, f64fmaf64x, f64sqrtf64x)
	REST(D, Q, f64subf128, f64mulf128, f64divf128, f64fmaf128, f64sqrtf128)
	REST(_Float64x, Q, f64xsubf128, f64xmulf128, f64xdivf128, f64xfmaf128, f64xsqrtf128)

	float (*add)(double, double) = CALL(void *, fadd), (*div)(double, double) = CALL(void *, fdiv), (*mul)(double, double) = CALL(void *, fmul);
	FAILS(add(INFINITY, -INFINITY), FE_INVALID, EDOM);
	FAILS(div(1, 0), FE_DIVBYZERO, ERANGE);
	FAILS(mul(1e30, 1e30), FE_OVERFLOW, ERANGE);
	// Follows the rounding mode, also for zero and for the largest number.
	fesetround(FE_DOWNWARD);
	CHECK(add(1, 0x1p-40) == 1 && add(1, -0x1p-40) == 1 - FLT_EPSILON / 2 && signbit(add(1, -1)) && mul(1e30, 1e30) == FLT_MAX);
	fesetround(FE_UPWARD);
	CHECK(add(1, 0x1p-40) == up && add(1, -0x1p-40) == 1 && !signbit(add(1, -1)) && mul(-1e30, 1e30) == -FLT_MAX);
	fesetround(FE_TONEAREST);
	DONE();
}

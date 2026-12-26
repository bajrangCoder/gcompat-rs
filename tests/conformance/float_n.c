// cflags: -O0 -fno-builtin -lm
// The _FloatN names are second names of the float, double and long double ones.
#include "check.h"
#include <complex.h>
#include <locale.h>
#include <math.h>

#define EQUAL(name, a, b)                                         \
	do {                                                          \
		if ((a) != (b)) {                                         \
			fprintf(stderr, #name ": differs from its base\n");   \
			failures++;                                           \
		}                                                         \
	} while (0)
#define UNARY(n, base, T, x) EQUAL(n, CALL(T (*)(T), n)(x), base((T)x))
#define BINARY(n, base, T) EQUAL(n, CALL(T (*)(T, T), n)(2.5, 2), base((T)2.5, (T)2))
#define FMA(n, base, T) EQUAL(n, CALL(T (*)(T, T, T), n)(2.5, 2, 1), 6)
#define ORDER(n, base, T) EQUAL(n, CALL(T (*)(int, T), n)(2, 1.5), base(2, (T)1.5))
#define POWER(n, base, T, I) EQUAL(n, CALL(T (*)(T, I), n)(1.5, 3), 12)
#define INTEGER(n, base, T, R) EQUAL(n, CALL(R (*)(T), n)(8.25), base((T)8.25))
#define NAN_(n, base, T) CHECK(isnan(CALL(T (*)(const char *), n)("")))
#define FREXP(n, base, T)                              \
	do {                                               \
		int e = 0;                                     \
		EQUAL(n, CALL(T (*)(T, int *), n)(12, &e), 0.75); \
		EQUAL(n, e, 4);                                \
	} while (0)
#define MODF(n, base, T)                               \
	do {                                               \
		T whole = 0;                                   \
		EQUAL(n, CALL(T (*)(T, T *), n)(2.5, &whole), 0.5); \
		EQUAL(n, whole, 2);                            \
	} while (0)
#define SINCOS(n, base, T)                             \
	do {                                               \
		T s = 9, c = 9;                                \
		CALL(void (*)(T, T *, T *), n)(0, &s, &c);     \
		EQUAL(n, s, 0);                                \
		EQUAL(n, c, 1);                                \
	} while (0)
#define REMQUO(n, base, T)                             \
	do {                                               \
		int q = 0;                                     \
		EQUAL(n, CALL(T (*)(T, T, int *), n)(7, 2, &q), -1); \
		EQUAL(n, q & 7, 4);                            \
	} while (0)
#define GAMMA_R(n, base, T)                            \
	do {                                               \
		int sign = 0;                                  \
		T r = CALL(T (*)(T, int *), n)(-0.5, &sign);   \
		EQUAL(n, sign, -1);                            \
		EQUAL(n, fabsl(r - 1.2655121234846454L) < 1e-6, 1); \
	} while (0)
#define COMPLEX(n, base, T) EQUAL(n, CALL(T _Complex (*)(T _Complex), n)(0.5 + 0.25 * I), base((T _Complex)(0.5 + 0.25 * I)))
#define PART(n, base, T) EQUAL(n, CALL(T (*)(T _Complex), n)(3 + 4 * I), base((T _Complex)(3 + 4 * I)))
#define CPOW(n, base, T) EQUAL(n, CALL(T _Complex (*)(T _Complex, T _Complex), n)(2 + I, 2), base((T _Complex)(2 + I), (T _Complex)2))

#include <wchar.h>

#define PARSE(n, T) CHECK(CALL(T (*)(const char *, char **), n)("2.5x", NULL) == 2.5)
#define PARSE_L(n, T) CHECK(CALL(T (*)(const char *, char **, locale_t), n)("2.5x", NULL, c) == 2.5)
#define WPARSE(n, T) CHECK(CALL(T (*)(const wchar_t *, wchar_t **), n)(L"2.5x", NULL) == 2.5)
#define WPARSE_L(n, T) CHECK(CALL(T (*)(const wchar_t *, wchar_t **, locale_t), n)(L"2.5x", NULL, c) == 2.5)

int main(void) {
#if __LDBL_MANT_DIG__ == 113
	UNARY(acosf128, acosl, long double, 0.625);
	UNARY(acoshf128, acoshl, long double, 1.25);
	UNARY(asinf128, asinl, long double, 0.625);
	UNARY(asinhf128, asinhl, long double, 0.625);
	UNARY(atanf128, atanl, long double, 0.625);
	BINARY(atan2f128, atan2l, long double);
	UNARY(atanhf128, atanhl, long double, 0.625);
	PART(cabsf128, cabsl, long double);
	COMPLEX(cacosf128, cacosl, long double);
	COMPLEX(cacoshf128, cacoshl, long double);
	PART(cargf128, cargl, long double);
	COMPLEX(casinf128, casinl, long double);
	COMPLEX(casinhf128, casinhl, long double);
	COMPLEX(catanf128, catanl, long double);
	COMPLEX(catanhf128, catanhl, long double);
	UNARY(cbrtf128, cbrtl, long double, 0.625);
	COMPLEX(ccosf128, ccosl, long double);
	COMPLEX(ccoshf128, ccoshl, long double);
	UNARY(ceilf128, ceill, long double, 0.625);
	COMPLEX(cexpf128, cexpl, long double);
	PART(cimagf128, cimagl, long double);
	COMPLEX(clogf128, clogl, long double);
	COMPLEX(conjf128, conjl, long double);
	BINARY(copysignf128, copysignl, long double);
	UNARY(cosf128, cosl, long double, 0.625);
	UNARY(coshf128, coshl, long double, 0.625);
	CPOW(cpowf128, cpowl, long double);
	COMPLEX(cprojf128, cprojl, long double);
	PART(crealf128, creall, long double);
	COMPLEX(csinf128, csinl, long double);
	COMPLEX(csinhf128, csinhl, long double);
	COMPLEX(csqrtf128, csqrtl, long double);
	COMPLEX(ctanf128, ctanl, long double);
	COMPLEX(ctanhf128, ctanhl, long double);
	UNARY(erff128, erfl, long double, 0.625);
	UNARY(erfcf128, erfcl, long double, 0.625);
	UNARY(expf128, expl, long double, 0.625);
	UNARY(exp10f128, exp10l, long double, 0.625);
	UNARY(exp2f128, exp2l, long double, 0.625);
	UNARY(expm1f128, expm1l, long double, 0.625);
	UNARY(fabsf128, fabsl, long double, 0.625);
	BINARY(fdimf128, fdiml, long double);
	UNARY(floorf128, floorl, long double, 0.625);
	FMA(fmaf128, fmal, long double);
	BINARY(fmaxf128, fmaxl, long double);
	BINARY(fminf128, fminl, long double);
	BINARY(fmodf128, fmodl, long double);
	FREXP(frexpf128, frexpl, long double);
	BINARY(hypotf128, hypotl, long double);
	INTEGER(ilogbf128, ilogbl, long double, int);
	POWER(ldexpf128, ldexpl, long double, int);
	UNARY(lgammaf128, lgammal, long double, 0.625);
	GAMMA_R(lgammaf128_r, lgammal_r, long double);
	INTEGER(llrintf128, llrintl, long double, long long);
	INTEGER(llroundf128, llroundl, long double, long long);
	UNARY(logf128, logl, long double, 0.625);
	UNARY(log10f128, log10l, long double, 0.625);
	UNARY(log1pf128, log1pl, long double, 0.625);
	UNARY(log2f128, log2l, long double, 0.625);
	UNARY(logbf128, logbl, long double, 0.625);
	INTEGER(lrintf128, lrintl, long double, long);
	INTEGER(lroundf128, lroundl, long double, long);
	MODF(modff128, modfl, long double);
	NAN_(nanf128, nanl, long double);
	UNARY(nearbyintf128, nearbyintl, long double, 0.625);
	BINARY(nextafterf128, nextafterl, long double);
	BINARY(powf128, powl, long double);
	BINARY(remainderf128, remainderl, long double);
	REMQUO(remquof128, remquol, long double);
	UNARY(rintf128, rintl, long double, 0.625);
	UNARY(roundf128, roundl, long double, 0.625);
	POWER(scalblnf128, scalblnl, long double, long);
	POWER(scalbnf128, scalbnl, long double, int);
	UNARY(sinf128, sinl, long double, 0.625);
	SINCOS(sincosf128, sincosl, long double);
	UNARY(sinhf128, sinhl, long double, 0.625);
	UNARY(sqrtf128, sqrtl, long double, 0.625);
	UNARY(tanf128, tanl, long double, 0.625);
	UNARY(tanhf128, tanhl, long double, 0.625);
	UNARY(tgammaf128, tgammal, long double, 0.625);
	UNARY(truncf128, truncl, long double, 0.625);
#endif
	UNARY(acosf32, acosf, float, 0.625);
	UNARY(acosf32x, acos, double, 0.625);
	UNARY(acosf64, acos, double, 0.625);
	UNARY(acosf64x, acosl, long double, 0.625);
	UNARY(acoshf32, acoshf, float, 1.25);
	UNARY(acoshf32x, acosh, double, 1.25);
	UNARY(acoshf64, acosh, double, 1.25);
	UNARY(acoshf64x, acoshl, long double, 1.25);
	UNARY(asinf32, asinf, float, 0.625);
	UNARY(asinf32x, asin, double, 0.625);
	UNARY(asinf64, asin, double, 0.625);
	UNARY(asinf64x, asinl, long double, 0.625);
	UNARY(asinhf32, asinhf, float, 0.625);
	UNARY(asinhf32x, asinh, double, 0.625);
	UNARY(asinhf64, asinh, double, 0.625);
	UNARY(asinhf64x, asinhl, long double, 0.625);
	UNARY(atanf32, atanf, float, 0.625);
	UNARY(atanf32x, atan, double, 0.625);
	UNARY(atanf64, atan, double, 0.625);
	UNARY(atanf64x, atanl, long double, 0.625);
	BINARY(atan2f32, atan2f, float);
	BINARY(atan2f32x, atan2, double);
	BINARY(atan2f64, atan2, double);
	BINARY(atan2f64x, atan2l, long double);
	UNARY(atanhf32, atanhf, float, 0.625);
	UNARY(atanhf32x, atanh, double, 0.625);
	UNARY(atanhf64, atanh, double, 0.625);
	UNARY(atanhf64x, atanhl, long double, 0.625);
	PART(cabsf32, cabsf, float);
	PART(cabsf32x, cabs, double);
	PART(cabsf64, cabs, double);
	PART(cabsf64x, cabsl, long double);
	COMPLEX(cacosf32, cacosf, float);
	COMPLEX(cacosf32x, cacos, double);
	COMPLEX(cacosf64, cacos, double);
	COMPLEX(cacosf64x, cacosl, long double);
	COMPLEX(cacoshf32, cacoshf, float);
	COMPLEX(cacoshf32x, cacosh, double);
	COMPLEX(cacoshf64, cacosh, double);
	COMPLEX(cacoshf64x, cacoshl, long double);
	PART(cargf32, cargf, float);
	PART(cargf32x, carg, double);
	PART(cargf64, carg, double);
	PART(cargf64x, cargl, long double);
	COMPLEX(casinf32, casinf, float);
	COMPLEX(casinf32x, casin, double);
	COMPLEX(casinf64, casin, double);
	COMPLEX(casinf64x, casinl, long double);
	COMPLEX(casinhf32, casinhf, float);
	COMPLEX(casinhf32x, casinh, double);
	COMPLEX(casinhf64, casinh, double);
	COMPLEX(casinhf64x, casinhl, long double);
	COMPLEX(catanf32, catanf, float);
	COMPLEX(catanf32x, catan, double);
	COMPLEX(catanf64, catan, double);
	COMPLEX(catanf64x, catanl, long double);
	COMPLEX(catanhf32, catanhf, float);
	COMPLEX(catanhf32x, catanh, double);
	COMPLEX(catanhf64, catanh, double);
	COMPLEX(catanhf64x, catanhl, long double);
	UNARY(cbrtf32, cbrtf, float, 0.625);
	UNARY(cbrtf32x, cbrt, double, 0.625);
	UNARY(cbrtf64, cbrt, double, 0.625);
	UNARY(cbrtf64x, cbrtl, long double, 0.625);
	COMPLEX(ccosf32, ccosf, float);
	COMPLEX(ccosf32x, ccos, double);
	COMPLEX(ccosf64, ccos, double);
	COMPLEX(ccosf64x, ccosl, long double);
	COMPLEX(ccoshf32, ccoshf, float);
	COMPLEX(ccoshf32x, ccosh, double);
	COMPLEX(ccoshf64, ccosh, double);
	COMPLEX(ccoshf64x, ccoshl, long double);
	UNARY(ceilf32, ceilf, float, 0.625);
	UNARY(ceilf32x, ceil, double, 0.625);
	UNARY(ceilf64, ceil, double, 0.625);
	UNARY(ceilf64x, ceill, long double, 0.625);
	COMPLEX(cexpf32, cexpf, float);
	COMPLEX(cexpf32x, cexp, double);
	COMPLEX(cexpf64, cexp, double);
	COMPLEX(cexpf64x, cexpl, long double);
	PART(cimagf32, cimagf, float);
	PART(cimagf32x, cimag, double);
	PART(cimagf64, cimag, double);
	PART(cimagf64x, cimagl, long double);
	COMPLEX(clogf32, clogf, float);
	COMPLEX(clogf32x, clog, double);
	COMPLEX(clogf64, clog, double);
	COMPLEX(clogf64x, clogl, long double);
	COMPLEX(conjf32, conjf, float);
	COMPLEX(conjf32x, conj, double);
	COMPLEX(conjf64, conj, double);
	COMPLEX(conjf64x, conjl, long double);
	BINARY(copysignf32, copysignf, float);
	BINARY(copysignf32x, copysign, double);
	BINARY(copysignf64, copysign, double);
	BINARY(copysignf64x, copysignl, long double);
	UNARY(cosf32, cosf, float, 0.625);
	UNARY(cosf32x, cos, double, 0.625);
	UNARY(cosf64, cos, double, 0.625);
	UNARY(cosf64x, cosl, long double, 0.625);
	UNARY(coshf32, coshf, float, 0.625);
	UNARY(coshf32x, cosh, double, 0.625);
	UNARY(coshf64, cosh, double, 0.625);
	UNARY(coshf64x, coshl, long double, 0.625);
	CPOW(cpowf32, cpowf, float);
	CPOW(cpowf32x, cpow, double);
	CPOW(cpowf64, cpow, double);
	CPOW(cpowf64x, cpowl, long double);
	COMPLEX(cprojf32, cprojf, float);
	COMPLEX(cprojf32x, cproj, double);
	COMPLEX(cprojf64, cproj, double);
	COMPLEX(cprojf64x, cprojl, long double);
	PART(crealf32, crealf, float);
	PART(crealf32x, creal, double);
	PART(crealf64, creal, double);
	PART(crealf64x, creall, long double);
	COMPLEX(csinf32, csinf, float);
	COMPLEX(csinf32x, csin, double);
	COMPLEX(csinf64, csin, double);
	COMPLEX(csinf64x, csinl, long double);
	COMPLEX(csinhf32, csinhf, float);
	COMPLEX(csinhf32x, csinh, double);
	COMPLEX(csinhf64, csinh, double);
	COMPLEX(csinhf64x, csinhl, long double);
	COMPLEX(csqrtf32, csqrtf, float);
	COMPLEX(csqrtf32x, csqrt, double);
	COMPLEX(csqrtf64, csqrt, double);
	COMPLEX(csqrtf64x, csqrtl, long double);
	COMPLEX(ctanf32, ctanf, float);
	COMPLEX(ctanf32x, ctan, double);
	COMPLEX(ctanf64, ctan, double);
	COMPLEX(ctanf64x, ctanl, long double);
	COMPLEX(ctanhf32, ctanhf, float);
	COMPLEX(ctanhf32x, ctanh, double);
	COMPLEX(ctanhf64, ctanh, double);
	COMPLEX(ctanhf64x, ctanhl, long double);
	UNARY(erff32, erff, float, 0.625);
	UNARY(erff32x, erf, double, 0.625);
	UNARY(erff64, erf, double, 0.625);
	UNARY(erff64x, erfl, long double, 0.625);
	UNARY(erfcf32, erfcf, float, 0.625);
	UNARY(erfcf32x, erfc, double, 0.625);
	UNARY(erfcf64, erfc, double, 0.625);
	UNARY(erfcf64x, erfcl, long double, 0.625);
	UNARY(expf32, expf, float, 0.625);
	UNARY(expf32x, exp, double, 0.625);
	UNARY(expf64, exp, double, 0.625);
	UNARY(expf64x, expl, long double, 0.625);
	UNARY(exp10f32, exp10f, float, 0.625);
	UNARY(exp10f32x, exp10, double, 0.625);
	UNARY(exp10f64, exp10, double, 0.625);
	UNARY(exp10f64x, exp10l, long double, 0.625);
	UNARY(exp2f32, exp2f, float, 0.625);
	UNARY(exp2f32x, exp2, double, 0.625);
	UNARY(exp2f64, exp2, double, 0.625);
	UNARY(exp2f64x, exp2l, long double, 0.625);
	UNARY(expm1f32, expm1f, float, 0.625);
	UNARY(expm1f32x, expm1, double, 0.625);
	UNARY(expm1f64, expm1, double, 0.625);
	UNARY(expm1f64x, expm1l, long double, 0.625);
	UNARY(fabsf32, fabsf, float, 0.625);
	UNARY(fabsf32x, fabs, double, 0.625);
	UNARY(fabsf64, fabs, double, 0.625);
	UNARY(fabsf64x, fabsl, long double, 0.625);
	BINARY(fdimf32, fdimf, float);
	BINARY(fdimf32x, fdim, double);
	BINARY(fdimf64, fdim, double);
	BINARY(fdimf64x, fdiml, long double);
	UNARY(floorf32, floorf, float, 0.625);
	UNARY(floorf32x, floor, double, 0.625);
	UNARY(floorf64, floor, double, 0.625);
	UNARY(floorf64x, floorl, long double, 0.625);
	FMA(fmaf32, fmaf, float);
	FMA(fmaf32x, fma, double);
	FMA(fmaf64, fma, double);
	FMA(fmaf64x, fmal, long double);
	BINARY(fmaxf32, fmaxf, float);
	BINARY(fmaxf32x, fmax, double);
	BINARY(fmaxf64, fmax, double);
	BINARY(fmaxf64x, fmaxl, long double);
	BINARY(fminf32, fminf, float);
	BINARY(fminf32x, fmin, double);
	BINARY(fminf64, fmin, double);
	BINARY(fminf64x, fminl, long double);
	BINARY(fmodf32, fmodf, float);
	BINARY(fmodf32x, fmod, double);
	BINARY(fmodf64, fmod, double);
	BINARY(fmodf64x, fmodl, long double);
	FREXP(frexpf32, frexpf, float);
	FREXP(frexpf32x, frexp, double);
	FREXP(frexpf64, frexp, double);
	FREXP(frexpf64x, frexpl, long double);
	BINARY(hypotf32, hypotf, float);
	BINARY(hypotf32x, hypot, double);
	BINARY(hypotf64, hypot, double);
	BINARY(hypotf64x, hypotl, long double);
	INTEGER(ilogbf32, ilogbf, float, int);
	INTEGER(ilogbf32x, ilogb, double, int);
	INTEGER(ilogbf64, ilogb, double, int);
	INTEGER(ilogbf64x, ilogbl, long double, int);
	UNARY(j0f32, j0f, float, 0.625);
	UNARY(j0f32x, j0, double, 0.625);
	UNARY(j0f64, j0, double, 0.625);
	UNARY(j1f32, j1f, float, 0.625);
	UNARY(j1f32x, j1, double, 0.625);
	UNARY(j1f64, j1, double, 0.625);
	ORDER(jnf32, jnf, float);
	ORDER(jnf32x, jn, double);
	ORDER(jnf64, jn, double);
	POWER(ldexpf32, ldexpf, float, int);
	POWER(ldexpf32x, ldexp, double, int);
	POWER(ldexpf64, ldexp, double, int);
	POWER(ldexpf64x, ldexpl, long double, int);
	UNARY(lgammaf32, lgammaf, float, 0.625);
	UNARY(lgammaf32x, lgamma, double, 0.625);
	UNARY(lgammaf64, lgamma, double, 0.625);
	UNARY(lgammaf64x, lgammal, long double, 0.625);
	GAMMA_R(lgammaf32_r, lgammaf_r, float);
	GAMMA_R(lgammaf32x_r, lgamma_r, double);
	GAMMA_R(lgammaf64_r, lgamma_r, double);
	GAMMA_R(lgammaf64x_r, lgammal_r, long double);
	INTEGER(llrintf32, llrintf, float, long long);
	INTEGER(llrintf32x, llrint, double, long long);
	INTEGER(llrintf64, llrint, double, long long);
	INTEGER(llrintf64x, llrintl, long double, long long);
	INTEGER(llroundf32, llroundf, float, long long);
	INTEGER(llroundf32x, llround, double, long long);
	INTEGER(llroundf64, llround, double, long long);
	INTEGER(llroundf64x, llroundl, long double, long long);
	UNARY(logf32, logf, float, 0.625);
	UNARY(logf32x, log, double, 0.625);
	UNARY(logf64, log, double, 0.625);
	UNARY(logf64x, logl, long double, 0.625);
	UNARY(log10f32, log10f, float, 0.625);
	UNARY(log10f32x, log10, double, 0.625);
	UNARY(log10f64, log10, double, 0.625);
	UNARY(log10f64x, log10l, long double, 0.625);
	UNARY(log1pf32, log1pf, float, 0.625);
	UNARY(log1pf32x, log1p, double, 0.625);
	UNARY(log1pf64, log1p, double, 0.625);
	UNARY(log1pf64x, log1pl, long double, 0.625);
	UNARY(log2f32, log2f, float, 0.625);
	UNARY(log2f32x, log2, double, 0.625);
	UNARY(log2f64, log2, double, 0.625);
	UNARY(log2f64x, log2l, long double, 0.625);
	UNARY(logbf32, logbf, float, 0.625);
	UNARY(logbf32x, logb, double, 0.625);
	UNARY(logbf64, logb, double, 0.625);
	UNARY(logbf64x, logbl, long double, 0.625);
	INTEGER(lrintf32, lrintf, float, long);
	INTEGER(lrintf32x, lrint, double, long);
	INTEGER(lrintf64, lrint, double, long);
	INTEGER(lrintf64x, lrintl, long double, long);
	INTEGER(lroundf32, lroundf, float, long);
	INTEGER(lroundf32x, lround, double, long);
	INTEGER(lroundf64, lround, double, long);
	INTEGER(lroundf64x, lroundl, long double, long);
	MODF(modff32, modff, float);
	MODF(modff32x, modf, double);
	MODF(modff64, modf, double);
	MODF(modff64x, modfl, long double);
	NAN_(nanf32, nanf, float);
	NAN_(nanf32x, nan, double);
	NAN_(nanf64, nan, double);
	NAN_(nanf64x, nanl, long double);
	UNARY(nearbyintf32, nearbyintf, float, 0.625);
	UNARY(nearbyintf32x, nearbyint, double, 0.625);
	UNARY(nearbyintf64, nearbyint, double, 0.625);
	UNARY(nearbyintf64x, nearbyintl, long double, 0.625);
	BINARY(nextafterf32, nextafterf, float);
	BINARY(nextafterf32x, nextafter, double);
	BINARY(nextafterf64, nextafter, double);
	BINARY(nextafterf64x, nextafterl, long double);
	BINARY(powf32, powf, float);
	BINARY(powf32x, pow, double);
	BINARY(powf64, pow, double);
	BINARY(powf64x, powl, long double);
	BINARY(remainderf32, remainderf, float);
	BINARY(remainderf32x, remainder, double);
	BINARY(remainderf64, remainder, double);
	BINARY(remainderf64x, remainderl, long double);
	REMQUO(remquof32, remquof, float);
	REMQUO(remquof32x, remquo, double);
	REMQUO(remquof64, remquo, double);
	REMQUO(remquof64x, remquol, long double);
	UNARY(rintf32, rintf, float, 0.625);
	UNARY(rintf32x, rint, double, 0.625);
	UNARY(rintf64, rint, double, 0.625);
	UNARY(rintf64x, rintl, long double, 0.625);
	UNARY(roundf32, roundf, float, 0.625);
	UNARY(roundf32x, round, double, 0.625);
	UNARY(roundf64, round, double, 0.625);
	UNARY(roundf64x, roundl, long double, 0.625);
	POWER(scalblnf32, scalblnf, float, long);
	POWER(scalblnf32x, scalbln, double, long);
	POWER(scalblnf64, scalbln, double, long);
	POWER(scalblnf64x, scalblnl, long double, long);
	POWER(scalbnf32, scalbnf, float, int);
	POWER(scalbnf32x, scalbn, double, int);
	POWER(scalbnf64, scalbn, double, int);
	POWER(scalbnf64x, scalbnl, long double, int);
	UNARY(sinf32, sinf, float, 0.625);
	UNARY(sinf32x, sin, double, 0.625);
	UNARY(sinf64, sin, double, 0.625);
	UNARY(sinf64x, sinl, long double, 0.625);
	SINCOS(sincosf32, sincosf, float);
	SINCOS(sincosf32x, sincos, double);
	SINCOS(sincosf64, sincos, double);
	SINCOS(sincosf64x, sincosl, long double);
	UNARY(sinhf32, sinhf, float, 0.625);
	UNARY(sinhf32x, sinh, double, 0.625);
	UNARY(sinhf64, sinh, double, 0.625);
	UNARY(sinhf64x, sinhl, long double, 0.625);
	UNARY(sqrtf32, sqrtf, float, 0.625);
	UNARY(sqrtf32x, sqrt, double, 0.625);
	UNARY(sqrtf64, sqrt, double, 0.625);
	UNARY(sqrtf64x, sqrtl, long double, 0.625);
	UNARY(tanf32, tanf, float, 0.625);
	UNARY(tanf32x, tan, double, 0.625);
	UNARY(tanf64, tan, double, 0.625);
	UNARY(tanf64x, tanl, long double, 0.625);
	UNARY(tanhf32, tanhf, float, 0.625);
	UNARY(tanhf32x, tanh, double, 0.625);
	UNARY(tanhf64, tanh, double, 0.625);
	UNARY(tanhf64x, tanhl, long double, 0.625);
	UNARY(tgammaf32, tgammaf, float, 0.625);
	UNARY(tgammaf32x, tgamma, double, 0.625);
	UNARY(tgammaf64, tgamma, double, 0.625);
	UNARY(tgammaf64x, tgammal, long double, 0.625);
	UNARY(truncf32, truncf, float, 0.625);
	UNARY(truncf32x, trunc, double, 0.625);
	UNARY(truncf64, trunc, double, 0.625);
	UNARY(truncf64x, truncl, long double, 0.625);
	UNARY(y0f32, y0f, float, 0.625);
	UNARY(y0f32x, y0, double, 0.625);
	UNARY(y0f64, y0, double, 0.625);
	UNARY(y1f32, y1f, float, 0.625);
	UNARY(y1f32x, y1, double, 0.625);
	UNARY(y1f64, y1, double, 0.625);
	ORDER(ynf32, ynf, float);
	ORDER(ynf32x, yn, double);
	ORDER(ynf64, yn, double);
	locale_t c = newlocale(LC_ALL_MASK, "C", (locale_t)0);
	PARSE(strtof32, float);
	PARSE_L(strtof32_l, float);
	WPARSE(wcstof32, float);
	WPARSE_L(wcstof32_l, float);
	PARSE(strtof64, double);
	PARSE_L(strtof64_l, double);
	WPARSE(wcstof64, double);
	WPARSE_L(wcstof64_l, double);
	PARSE(strtof32x, double);
	PARSE_L(strtof32x_l, double);
	WPARSE(wcstof32x, double);
	WPARSE_L(wcstof32x_l, double);
	PARSE(strtof64x, long double);
	PARSE_L(strtof64x_l, long double);
	WPARSE(wcstof64x, long double);
	WPARSE_L(wcstof64x_l, long double);
#if __LDBL_MANT_DIG__ == 113
	PARSE(strtof128, long double);
	PARSE_L(strtof128_l, long double);
	WPARSE(wcstof128, long double);
	WPARSE_L(wcstof128_l, long double);
#endif
	DONE();
}

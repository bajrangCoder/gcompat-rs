// cflags: -O0 -fno-builtin -lm
// The names that -ffast-math code called before glibc 2.31.
#include "check.h"
#include <complex.h>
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

int main(void) {
	UNARY(__acos_finite, acos, double, 0.625);
	UNARY(__acosf_finite, acosf, float, 0.625);
	UNARY(__acosl_finite, acosl, long double, 0.625);
	UNARY(__acosh_finite, acosh, double, 1.25);
	UNARY(__acoshf_finite, acoshf, float, 1.25);
	UNARY(__acoshl_finite, acoshl, long double, 1.25);
	UNARY(__asin_finite, asin, double, 0.625);
	UNARY(__asinf_finite, asinf, float, 0.625);
	UNARY(__asinl_finite, asinl, long double, 0.625);
	BINARY(__atan2_finite, atan2, double);
	BINARY(__atan2f_finite, atan2f, float);
	BINARY(__atan2l_finite, atan2l, long double);
	UNARY(__atanh_finite, atanh, double, 0.625);
	UNARY(__atanhf_finite, atanhf, float, 0.625);
	UNARY(__atanhl_finite, atanhl, long double, 0.625);
	UNARY(__cosh_finite, cosh, double, 0.625);
	UNARY(__coshf_finite, coshf, float, 0.625);
	UNARY(__coshl_finite, coshl, long double, 0.625);
	UNARY(__exp_finite, exp, double, 0.625);
	UNARY(__expf_finite, expf, float, 0.625);
	UNARY(__expl_finite, expl, long double, 0.625);
	UNARY(__exp10_finite, exp10, double, 0.625);
	UNARY(__exp10f_finite, exp10f, float, 0.625);
	UNARY(__exp10l_finite, exp10l, long double, 0.625);
	UNARY(__exp2_finite, exp2, double, 0.625);
	UNARY(__exp2f_finite, exp2f, float, 0.625);
	UNARY(__exp2l_finite, exp2l, long double, 0.625);
	BINARY(__fmod_finite, fmod, double);
	BINARY(__fmodf_finite, fmodf, float);
	BINARY(__fmodl_finite, fmodl, long double);
	BINARY(__hypot_finite, hypot, double);
	BINARY(__hypotf_finite, hypotf, float);
	BINARY(__hypotl_finite, hypotl, long double);
	UNARY(__j0_finite, j0, double, 0.625);
	UNARY(__j0f_finite, j0f, float, 0.625);
	UNARY(__j1_finite, j1, double, 0.625);
	UNARY(__j1f_finite, j1f, float, 0.625);
	ORDER(__jn_finite, jn, double);
	ORDER(__jnf_finite, jnf, float);
	GAMMA_R(__lgamma_r_finite, lgamma_r, double);
	GAMMA_R(__lgammaf_r_finite, lgammaf_r, float);
	GAMMA_R(__lgammal_r_finite, lgammal_r, long double);
	UNARY(__log_finite, log, double, 0.625);
	UNARY(__logf_finite, logf, float, 0.625);
	UNARY(__logl_finite, logl, long double, 0.625);
	UNARY(__log10_finite, log10, double, 0.625);
	UNARY(__log10f_finite, log10f, float, 0.625);
	UNARY(__log10l_finite, log10l, long double, 0.625);
	UNARY(__log2_finite, log2, double, 0.625);
	UNARY(__log2f_finite, log2f, float, 0.625);
	UNARY(__log2l_finite, log2l, long double, 0.625);
	BINARY(__pow_finite, pow, double);
	BINARY(__powf_finite, powf, float);
	BINARY(__powl_finite, powl, long double);
	BINARY(__remainder_finite, remainder, double);
	BINARY(__remainderf_finite, remainderf, float);
	BINARY(__remainderl_finite, remainderl, long double);
	BINARY(__scalb_finite, scalb, double);
	BINARY(__scalbf_finite, scalbf, float);
	UNARY(__sinh_finite, sinh, double, 0.625);
	UNARY(__sinhf_finite, sinhf, float, 0.625);
	UNARY(__sinhl_finite, sinhl, long double, 0.625);
	UNARY(__sqrt_finite, sqrt, double, 0.625);
	UNARY(__sqrtf_finite, sqrtf, float, 0.625);
	UNARY(__sqrtl_finite, sqrtl, long double, 0.625);
	UNARY(__y0_finite, y0, double, 0.625);
	UNARY(__y0f_finite, y0f, float, 0.625);
	UNARY(__y1_finite, y1, double, 0.625);
	UNARY(__y1f_finite, y1f, float, 0.625);
	ORDER(__yn_finite, yn, double);
	ORDER(__ynf_finite, ynf, float);
	// The size of tgamma's result, with the sign apart.
	int sign = 0;
	CHECK(CALL(double (*)(double, int *), __gamma_r_finite)(-0.5, &sign) == -tgamma(-0.5) && sign == -1);
	CHECK(CALL(float (*)(float, int *), __gammaf_r_finite)(4, &sign) == 6 && sign >= 0);
	CHECK(CALL(float (*)(float, int *), __gammaf_r_finite)(-0.5, &sign) * sign < -3.5);
	CHECK(CALL(double (*)(double, int *), __gamma_r_finite)(4, &sign) == 6 && sign >= 0);
	DONE();
}

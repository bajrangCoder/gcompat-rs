// cflags: -lm -fno-builtin
// Maximum and minimum, neighbours, rounding to integers, NaN payloads.
#include "all_types.h"
#define FROM_(n, T, eps, x, how, width, want)                                                            \
	do {                                                                                                 \
		/* Returns an integer up to glibc 2.42 and a floating value since. */                            \
		T f_ = CALL(T (*)(T, int, unsigned), n)(x, how, width);                                          \
		intmax_t i_ = CALL(intmax_t (*)(T, int, unsigned), n)(x, how, width);                            \
		if (!(f_ == (T)(want)) && i_ != (want)) COMPLAIN(n, __LINE__);                                   \
	} while (0);
#define FROM(n, ...) FOR_ALL(FROM_, n, __VA_ARGS__)
#define LLOGB_(n, T, eps, x, want) if (CALL(long (*)(T), n)(x) != (want)) COMPLAIN(n, __LINE__);
// setpayload, setpayloadsig, getpayload, canonicalize, totalorder, totalordermag of one type.
#define NANS(T, set, setsig, get, canon, order, ordermag)                                                 \
	do {                                                                                                  \
		T q = 1, s = 1, c = 1, one = 1, minus = -1;                                                       \
		int (*to)(const T *, const T *) = CALL(void *, order), (*tom)(const T *, const T *) = CALL(void *, ordermag); \
		CHECK(CALL(int (*)(T *, T), set)(&q, 77) == 0 && q != q && CALL(T (*)(const T *), get)(&q) == 77); \
		CHECK(CALL(int (*)(T *, T), setsig)(&s, 5) == 0 && s != s && CALL(T (*)(const T *), get)(&s) == 5); \
		CHECK(CALL(T (*)(const T *), get)(&one) == -1);                                                   \
		CHECK(to(&s, &q) && !to(&q, &s) && to(&one, &s) && to(&minus, &one) && !to(&one, &minus) && tom(&one, &minus)); \
		CHECK(CALL(int (*)(T *, const T *), canon)(&c, &s) == 0 && c != c && !to(&c, &s));                \
		CHECK(CALL(int (*)(T *, T), set)(&q, 0.5) != 0 && q == 0);                                        \
		CHECK(CALL(int (*)(T *, T), setsig)(&s, 0) != 0 && s == 0);                                       \
	} while (0)
int main(void) {
	SAME2(fmaximum, 0.0, -0.0, 0.0) SAME2(fmaximum, 1, NAN, NAN) SAME2(fminimum, 0.0, -0.0, -0.0) SAME2(fminimum, NAN, 1, NAN)
	SAME2(fmaximum_num, 1, NAN, 1) SAME2(fmaximum_num, -0.0, 0.0, 0.0) SAME2(fminimum_num, NAN, -2, -2) SAME2(fminimum_num, 1, 2, 1)
	SAME2(fmaximum_mag, 2, -3, -3) SAME2(fmaximum_mag, 3, -3, 3) SAME2(fminimum_mag, 2, -3, 2) SAME2(fminimum_mag, 3, -3, -3)
	SAME2(fmaximum_mag_num, NAN, -3, -3) SAME2(fminimum_mag_num, 2, NAN, 2) SAME2(fmaxmag, 2, -3, -3) SAME2(fminmag, 2, NAN, 2)
	SAME1(roundeven, 2.5, 2) SAME1(roundeven, 3.5, 4) SAME1(roundeven, -0.5, -0.0) SAME1(roundeven, -7.75, -8)
#define NEXT_(n, T, eps, up) SAME_(n, T, eps, CALL(T (*)(T), n)(1), up ? 1 + (T)eps : 1 - (T)eps / 2)
	FOR_ALL(NEXT_, nextup, 1) FOR_ALL(NEXT_, nextdown, 0)
	CHECK(CALL(double (*)(double), nextup)(0) == 0x1p-1074 && CALL(double (*)(double), nextdown)(-DBL_MAX) == -INFINITY);
	FROM(fromfp, 2.5, FP_INT_UPWARD, 8, 3) FROM(fromfp, -2.5, FP_INT_DOWNWARD, 8, -3) FROM(fromfpx, 2.5, FP_INT_TOWARDZERO, 8, 2)
	FROM(ufromfp, 2.5, FP_INT_TONEARESTFROMZERO, 8, 3) FROM(ufromfpx, 2.5, FP_INT_TONEAREST, 8, 2)
	feclearexcept(FE_ALL_EXCEPT);
	errno = 0;
	CALL(intmax_t (*)(double, int, unsigned), fromfp)(200, FP_INT_UPWARD, 8);
	CHECK(fetestexcept(FE_INVALID) && errno == EDOM);
	feclearexcept(FE_ALL_EXCEPT);
	CALL(intmax_t (*)(double, int, unsigned), fromfp)(2.5, FP_INT_UPWARD, 8);
	CHECK(!fetestexcept(FE_INEXACT));
	CALL(intmax_t (*)(double, int, unsigned), fromfpx)(2.5, FP_INT_UPWARD, 8);
	CHECK(fetestexcept(FE_INEXACT));
	FOR_ALL(LLOGB_, llogb, 10.5, 3) FOR_ALL(LLOGB_, llogb, 0, FP_LLOGB0) FOR_ALL(LLOGB_, llogb, INFINITY, LONG_MAX)

	NANS(double, setpayload, setpayloadsig, getpayload, canonicalize, totalorder, totalordermag);
	NANS(float, setpayloadf, setpayloadsigf, getpayloadf, canonicalizef, totalorderf, totalordermagf);
	NANS(long double, setpayloadl, setpayloadsigl, getpayloadl, canonicalizel, totalorderl, totalordermagl);
	NANS(float, setpayloadf32, setpayloadsigf32, getpayloadf32, canonicalizef32, totalorderf32, totalordermagf32);
	NANS(double, setpayloadf32x, setpayloadsigf32x, getpayloadf32x, canonicalizef32x, totalorderf32x, totalordermagf32x);
	NANS(double, setpayloadf64, setpayloadsigf64, getpayloadf64, canonicalizef64, totalorderf64, totalordermagf64);
	NANS(_Float64x, setpayloadf64x, setpayloadsigf64x, getpayloadf64x, canonicalizef64x, totalorderf64x, totalordermagf64x);
	NANS(Q, setpayloadf128, setpayloadsigf128, getpayloadf128, canonicalizef128, totalorderf128, totalordermagf128);

	double s;
	CALL(int (*)(double *, double), setpayloadsig)(&s, 1);
	float sf = __builtin_nansf("1");
	long double sl = __builtin_nansl("1");
	CHECK(CALL(int (*)(double), __issignaling)(s) && !CALL(int (*)(double), __issignaling)(NAN));
	CHECK(CALL(int (*)(float), __issignalingf)(sf) && CALL(int (*)(long double), __issignalingl)(sl));
	CHECK(CALL(int (*)(double, double), __iseqsig)(1, 1) && CALL(int (*)(float, float), __iseqsigf)(-0.0f, 0) && !CALL(int (*)(long double, long double), __iseqsigl)(1, 2));
	feclearexcept(FE_ALL_EXCEPT);
	CHECK(!CALL(int (*)(double, double), __iseqsig)(NAN, NAN) && fetestexcept(FE_INVALID));
	DONE();
}

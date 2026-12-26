// Runs a check on every type a <math.h> function exists for. Each function is
// named once, by the double version; `cargo xtask check` knows that a test with
// this header covers the names for the other types too.
#pragma once
#define __STDC_WANT_IEC_60559_TYPES_EXT__ 1
#include "check.h"
#include <fenv.h>
#include <float.h>
#include <limits.h>
#include <math.h>

// base, base##f, base##l and the _FloatN names; `Q` is the widest type.
typedef _Float128 Q;
#define FOR_FLOATN(X, n, ...)                     \
	X(n##f32, float, FLT_EPSILON, __VA_ARGS__)    \
	X(n##f32x, double, DBL_EPSILON, __VA_ARGS__)  \
	X(n##f64, double, DBL_EPSILON, __VA_ARGS__)   \
	X(n##f64x, _Float64x, FLT64X_EPSILON, __VA_ARGS__) \
	X(n##f128, Q, FLT128_EPSILON, __VA_ARGS__)
#define FOR_CLASSIC(X, n, ...)                    \
	X(n, double, DBL_EPSILON, __VA_ARGS__)        \
	X(n##f, float, FLT_EPSILON, __VA_ARGS__)      \
	X(n##l, long double, LDBL_EPSILON, __VA_ARGS__)
#define FOR_ALL(X, n, ...)         \
	FOR_CLASSIC(X, n, __VA_ARGS__) \
	FOR_FLOATN(X, n, __VA_ARGS__)

#define COMPLAIN(n, line) (fprintf(stderr, #n ": wrong at line %d\n", line), failures++)

// Within eight units in the last place.
#define NEAR_(n, T, eps, call, want)                                                 \
	do {                                                                             \
		T want_ = (T)(want), got_ = call, d_ = got_ > want_ ? got_ - want_ : want_ - got_; \
		if (!(d_ <= (want_ < 0 ? -want_ : want_) * 8 * eps)) COMPLAIN(n, __LINE__);  \
	} while (0);
// The same value, the sign of zero included; any NaN equals any other.
#define SAME_(n, T, eps, call, want)                                                       \
	do {                                                                                   \
		T want_ = (T)(want), got_ = call;                                                  \
		if (!(got_ == want_ && !signbit(got_) == !signbit(want_)) && !(got_ != got_ && want_ != want_)) \
			COMPLAIN(n, __LINE__);                                                         \
	} while (0);

#define NEAR1_(n, T, eps, x, want) NEAR_(n, T, eps, CALL(T (*)(T), n)(x), want)
#define NEAR2_(n, T, eps, x, y, want) NEAR_(n, T, eps, CALL(T (*)(T, T), n)(x, y), want)
#define NEARI_(n, T, eps, x, i, want) NEAR_(n, T, eps, CALL(T (*)(T, long long), n)(x, i), want)
#define NEARN_(n, T, eps, i, x, want) NEAR_(n, T, eps, CALL(T (*)(int, T), n)(i, x), want)
#define SAME1_(n, T, eps, x, want) SAME_(n, T, eps, CALL(T (*)(T), n)(x), want)
#define SAME2_(n, T, eps, x, y, want) SAME_(n, T, eps, CALL(T (*)(T, T), n)(x, y), want)
#define SAMEI_(n, T, eps, x, i, want) SAME_(n, T, eps, CALL(T (*)(T, long long), n)(x, i), want)

#define NEAR1(n, ...) FOR_ALL(NEAR1_, n, __VA_ARGS__)
#define NEAR2(n, ...) FOR_ALL(NEAR2_, n, __VA_ARGS__)
#define NEARI(n, ...) FOR_ALL(NEARI_, n, __VA_ARGS__)
#define SAME1(n, ...) FOR_ALL(SAME1_, n, __VA_ARGS__)
#define SAME2(n, ...) FOR_ALL(SAME2_, n, __VA_ARGS__)
#define SAMEI(n, ...) FOR_ALL(SAMEI_, n, __VA_ARGS__)

// Runs a call that must raise the exception and set errno.
#define FAILS(call, flag, error)                                                          \
	do {                                                                                  \
		feclearexcept(FE_ALL_EXCEPT);                                                     \
		errno = 0;                                                                        \
		volatile typeof(call) r_ = call;                                                  \
		CHECK(fetestexcept(flag) && errno == (error) && (error == EDOM ? r_ != r_ : isinf(r_))); \
	} while (0)

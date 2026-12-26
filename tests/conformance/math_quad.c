// cflags: -Wl,--no-as-needed -lm -fno-builtin
// _Float128, which is not the long double of x86.
#include "all_types.h"
int main(void) {
#ifndef __x86_64__
	SKIP("_Float128 is long double here");
#else
	Q inf = __builtin_inff128(), nan = __builtin_nanf128(""), one = 1;
	CHECK(CALL(int (*)(Q), __isinff128)(inf) == 1 && CALL(int (*)(Q), __isinff128)(-inf) == -1 && !CALL(int (*)(Q), __isinff128)(one));
	CHECK(CALL(int (*)(Q), __isnanf128)(nan) && !CALL(int (*)(Q), __isnanf128)(inf));
	CHECK(CALL(int (*)(Q), __finitef128)(one) && !CALL(int (*)(Q), __finitef128)(nan));
	CHECK(CALL(int (*)(Q), __signbitf128)(-one) && !CALL(int (*)(Q), __signbitf128)(one));
	CHECK(CALL(int (*)(Q), __fpclassifyf128)(one) == FP_NORMAL && CALL(int (*)(Q), __fpclassifyf128)(0) == FP_ZERO);
	CHECK(CALL(int (*)(Q), __fpclassifyf128)(FLT128_MIN / 2) == FP_SUBNORMAL && CALL(int (*)(Q), __fpclassifyf128)(nan) == FP_NAN && CALL(int (*)(Q), __fpclassifyf128)(inf) == FP_INFINITE);
	CHECK(CALL(int (*)(Q, Q), __iseqsigf128)(one, 1) && !CALL(int (*)(Q), __issignalingf128)(nan) && CALL(int (*)(Q), __issignalingf128)(__builtin_nansf128("")));
	union { long double v; struct { unsigned long m; unsigned short e; } b; } u = {.v = 1.5L}, zero = {.v = 0};
	int (*canonical)(long double) = CALL(void *, __iscanonicall);
	CHECK(canonical(u.v) && canonical(zero.v) && canonical(INFINITY) && canonical(LDBL_MIN / 4));
	u.b.m &= ~(1ul << 63);
	zero.b.m = 1ul << 63;
	CHECK(!canonical(u.v) && !canonical(zero.v));
	DONE();
#endif
}

// cflags: -fno-builtin
#include "check.h"
#define D(n) ((int (*)(double))need(#n))
#define F(n) ((int (*)(float))need(#n))
#define L(n) ((int (*)(long double))need(#n))
#define ALL(f, inf, minus, nan, one) \
	CHECK(f(__builtin_inf()) == inf); CHECK(f(-__builtin_inf()) == minus); \
	CHECK(!!f(__builtin_nan("")) == nan); CHECK(!!f(-1.5) == one); CHECK(!!f(0) == one)
int main(void) {
	ALL(D(isinf), 1, -1, 0, 0); ALL(D(__isinf), 1, -1, 0, 0);
	ALL(F(isinff), 1, -1, 0, 0); ALL(F(__isinff), 1, -1, 0, 0);
	ALL(L(isinfl), 1, -1, 0, 0); ALL(L(__isinfl), 1, -1, 0, 0);
	ALL(!!D(isnan), 0, 0, 1, 0); ALL(!!D(__isnan), 0, 0, 1, 0);
	ALL(!!F(isnanf), 0, 0, 1, 0); ALL(!!F(__isnanf), 0, 0, 1, 0);
	ALL(!!L(isnanl), 0, 0, 1, 0); ALL(!!L(__isnanl), 0, 0, 1, 0);
	ALL(!!D(__finite), 0, 0, 0, 1); ALL(!!F(__finitef), 0, 0, 0, 1);
	ALL(!!L(finitel), 0, 0, 0, 1); ALL(!!L(__finitel), 0, 0, 0, 1);
	DONE();
}

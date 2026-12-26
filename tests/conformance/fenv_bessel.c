// cflags: -lm -fno-builtin
#include "check.h"
#include <fenv.h>
#include <math.h>
// The real value, or on gcompat-rs a NaN that says why.
static int right(long double v, double want) {
	int ok = fabsl(v - want) < 1e-9L || (isnan(v) && errno == ENOSYS);
	errno = 0;
	return ok;
}
#define OLD(name) CALL(long double (*)(long double), name)
#define OLDN(name) CALL(long double (*)(int, long double), name)
int main(void) {
	CHECK(fegetexcept() == 0 && fedisableexcept(FE_ALL_EXCEPT) == 0);
	// Many ARM processors cannot trap.
	if (feenableexcept(FE_DIVBYZERO) == 0) {
		CHECK(fegetexcept() == FE_DIVBYZERO && feenableexcept(FE_INVALID) == FE_DIVBYZERO);
		CHECK(fedisableexcept(FE_DIVBYZERO) == (FE_DIVBYZERO | FE_INVALID) && fegetexcept() == FE_INVALID);
		fedisableexcept(FE_INVALID);
	}
	CHECK(fegetexcept() == 0);
	errno = 0;
	CHECK(right(j0l(1), j0(1)) && right(j1l(1), j1(1)) && right(jnl(2, 1), jn(2, 1)));
	CHECK(right(y0l(1), y0(1)) && right(y1l(1), y1(1)) && right(ynl(2, 1), yn(2, 1)));
	CHECK(right(OLD(__j0l_finite)(1), j0(1)) && right(OLD(__j1l_finite)(1), j1(1)) && right(OLDN(__jnl_finite)(2, 1), jn(2, 1)));
	CHECK(right(OLD(__y0l_finite)(1), y0(1)) && right(OLD(__y1l_finite)(1), y1(1)) && right(OLDN(__ynl_finite)(2, 1), yn(2, 1)));
	DONE();
}

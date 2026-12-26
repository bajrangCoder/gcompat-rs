// cflags: -lm -O0
#include "check.h"
#include <fenv.h>
#pragma STDC FENV_ACCESS ON
int main(void) {
	femode_t m;
	fexcept_t x;
	CHECK(fegetmode(&m) == 0);
	fesetround(FE_UPWARD);
	feclearexcept(FE_ALL_EXCEPT);
	CHECK(fesetexcept(FE_INVALID) == 0 && fetestexcept(FE_ALL_EXCEPT) == FE_INVALID);
	fegetexceptflag(&x, FE_ALL_EXCEPT);
	CHECK(fetestexceptflag(&x, FE_INVALID | FE_OVERFLOW) == FE_INVALID && fetestexceptflag(&x, FE_OVERFLOW) == 0);
	// The modes come back, the flags stay.
	CHECK(fesetmode(&m) == 0 && fegetround() == FE_TONEAREST && fetestexcept(FE_INVALID));
	fesetround(FE_DOWNWARD);
	CHECK(fesetmode(FE_DFL_MODE) == 0 && fegetround() == FE_TONEAREST && fetestexcept(FE_INVALID));
	// Raises the flag without a trap or another flag.
	feclearexcept(FE_ALL_EXCEPT);
	CHECK(fesetexcept(FE_OVERFLOW) == 0 && fetestexcept(FE_ALL_EXCEPT) == FE_OVERFLOW);
	DONE();
}

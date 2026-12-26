// cflags: -lm -fno-builtin
// The powers of glibc 2.42. Expected values: 128-bit results of glibc 2.44.
#include "all_types.h"
int main(void) {
	if (!dlsym(RTLD_DEFAULT, "powr")) SKIP("needs glibc 2.42");
	NEAR2(powr, 2.5, 3.25, 19.647397338795865754965086010294652571f128);
	NEAR2(powr, .75, -7.5, 8.6504863378169442393396375123402570965f128);
	NEARI(pown, 1.25, 17, 44.4089209850062616169452667236328125f128);
	NEARI(pown, -1.5, -9, -0.026012294873748920388152212569222172387f128);
	NEARI(rootn, 10, 3, 2.1544346900318837217592935665193504562f128);
	NEARI(rootn, -2.5, -5, -0.83255320740187314041584721835764673052f128);
	NEARI(compoundn, .0625, 12, 2.069889991779522375736632966436445713f128);
	NEARI(compoundn, -.25, -30, 5599.66567222936158216451573839377791f128);
	NEAR1(rsqrt, 3, 0.57735026918962576450914878050195750492f128);
	NEAR1(rsqrt, .625, 1.2649110640673517327995574177730874143f128);
	SAMEI(pown, 3, 5, 243) SAMEI(pown, -2, 3, -8) SAMEI(pown, NAN, 0, 1) NEARI(rootn, 27, 3, 3) SAMEI(rootn, -8, 3, -2) SAMEI(rootn, INFINITY, -3, 0.0)
	SAMEI(compoundn, 0.5, 2, 2.25) SAMEI(compoundn, -1, 4, 0.0) SAME2(powr, 4, 0.5, 2) SAME2(powr, 0.0, 3, 0.0) SAME1(rsqrt, 16, 0.25) SAME1(rsqrt, INFINITY, 0.0)
	double (*powr_)(double, double) = CALL(void *, powr), (*rsqrt_)(double) = CALL(void *, rsqrt);
	double (*pown_)(double, long long) = CALL(void *, pown), (*rootn_)(double, long long) = CALL(void *, rootn), (*compoundn_)(double, long long) = CALL(void *, compoundn);
	FAILS(powr_(-1, 2), FE_INVALID, EDOM);
	FAILS(powr_(0, 0), FE_INVALID, EDOM);
	FAILS(powr_(0, -1), FE_DIVBYZERO, ERANGE);
	FAILS(pown_(-0.0, -3), FE_DIVBYZERO, ERANGE);
	FAILS(pown_(10, 400), FE_OVERFLOW, ERANGE);
	FAILS(rootn_(-4, 2), FE_INVALID, EDOM);
	FAILS(rootn_(4, 0), FE_INVALID, EDOM);
	FAILS(compoundn_(-2, 1), FE_INVALID, EDOM);
	FAILS(rsqrt_(-1), FE_INVALID, EDOM);
	FAILS(rsqrt_(0), FE_DIVBYZERO, ERANGE);
	DONE();
}

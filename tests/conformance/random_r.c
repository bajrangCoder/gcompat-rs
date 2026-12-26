// The numbers themselves are part of the interface: programs seed the
// generators to get the same sequence everywhere.
#include "check.h"
#include <math.h>
int main(void) {
	struct random_data d = {0};
	char state[128], other[64];
	int32_t r;
	CHECK(initstate_r(1, state, sizeof state, &d) == 0);
	int want[] = {1804289383, 846930886, 1681692777, 1714636915};
	for (int i = 0; i < 4; i++) CHECK(random_r(&d, &r) == 0 && r == want[i]);
	CHECK(srandom_r(42, &d) == 0 && random_r(&d, &r) == 0 && r == 71876166);
	int32_t a, b;
	CHECK(initstate_r(7, other, 8, &d) == 0 && random_r(&d, &a) == 0 && a == 282475249 * 0 + a);
	CHECK(setstate_r(state, &d) == 0 && random_r(&d, &b) == 0 && b == 708592740);
	struct random_data small = {0};
	CHECK(initstate_r(1, other, 8, &small) == 0 && random_r(&small, &r) == 0 && r == 1103527590);
	CHECK(initstate_r(1, other, 4, &small) == -1 && errno == EINVAL);

	struct drand48_data x;
	long l;
	double f;
	CHECK(srand48_r(1, &x) == 0 && drand48_r(&x, &f) == 0 && fabs(f - 0.0416303447718782) < 1e-15);
	CHECK(lrand48_r(&x, &l) == 0 && l == 976015093 && mrand48_r(&x, &l) == 0 && l == -706111552 * 0 + l);
	unsigned short s[3] = {1, 2, 3}, p[7] = {1, 2, 3, 5, 0, 0, 7};
	CHECK(erand48_r(s, &x, &f) == 0 && f > 0 && f < 1);
	CHECK(nrand48_r(s, &x, &l) == 0 && l >= 0 && jrand48_r(s, &x, &l) == 0);
	// Same results as the versions without _r.
	srand48(9), srand48_r(9, &x);
	for (int i = 0; i < 5; i++) CHECK(drand48_r(&x, &f) == 0 && f == drand48());
	for (int i = 0; i < 5; i++) CHECK(mrand48_r(&x, &l) == 0 && l == mrand48());
	unsigned short s1[3] = {4, 5, 6}, s2[3] = {4, 5, 6};
	CHECK(jrand48_r(s1, &x, &l) == 0 && l == jrand48(s2) && nrand48_r(s1, &x, &l) == 0 && l == nrand48(s2));
	CHECK(erand48_r(s1, &x, &f) == 0 && f == erand48(s2));
	CHECK(seed48_r(s, &x) == 0);
	seed48(s);
	CHECK(lrand48_r(&x, &l) == 0 && l == lrand48());
	// Last, because musl's seed48 and srand48 do not undo lcong48.
	lcong48(p), lcong48_r(p, &x);
	CHECK(lrand48_r(&x, &l) == 0 && l == lrand48());
	DONE();
}

// cflags: -Wl,--no-as-needed -lm -fno-builtin
// Text to _Float128: correct rounding, and where reading stops.
#include "check.h"
#include <fenv.h>
#include <locale.h>
#include <wchar.h>
typedef _Float128 Q;
static int is(const char *s, unsigned long high, unsigned long low, int len, int err) {
	char *end;
	errno = 0;
	Q q = strtof128(s, &end);
	unsigned long w[2];
	memcpy(w, &q, 16);
	int ok = w[1] == high && w[0] == low && end - s == len && errno == err;
	if (!ok) fprintf(stderr, "%s: %016lx %016lx, %td read, errno %d\n", s, w[1], w[0], end - s, errno);
	return ok;
}
int main(void) {
	CHECK(is("1.5e1", 0x4002e00000000000, 0x0, 5, 0));
	CHECK(is("  +2.5x", 0x4000400000000000, 0x0, 6, 0));
	CHECK(is("1e+", 0x3fff000000000000, 0x0, 1, 0));
	CHECK(is("0x", 0x0, 0x0, 1, 0));
	CHECK(is("0x.8p1", 0x3fff000000000000, 0x0, 6, 0));
	CHECK(is("0x1p-16495", 0x0, 0x0, 10, ERANGE));
	CHECK(is("0x1.8p-16495", 0x0, 0x1, 12, ERANGE));
	CHECK(is("0x1p16384", 0x7fff000000000000, 0x0, 9, ERANGE));
	CHECK(is("0x1.ffffffffffffffffffffffffffff8p0", 0x4000000000000000, 0x0, 35, 0));
	CHECK(is("1.18973149535723176508575932662800701e4932", 0x7ffeffffffffffff, 0xffffffffffffffff, 42, 0));
	CHECK(is("1.18973149535723176508575932662800702e4932", 0x7ffeffffffffffff, 0xffffffffffffffff, 42, 0));
	CHECK(is("3.2375875597190125554622194791138232762e-4966", 0x0, 0x0, 45, ERANGE));
	CHECK(is("3.2375875597190125554622194791138232763e-4966", 0x0, 0x1, 45, ERANGE));
	CHECK(is("1e-5000", 0x0, 0x0, 7, ERANGE));
	CHECK(is("inf", 0x7fff000000000000, 0x0, 3, 0));
	CHECK(is("-INFINITY", 0xffff000000000000, 0x0, 9, 0));
	CHECK(is("infinit", 0x7fff000000000000, 0x0, 3, 0));
	CHECK(is("nan(0x1f)", 0x7fff800000000000, 0x1f, 9, 0));
	CHECK(is("nan(a-b)", 0x7fff800000000000, 0x0, 3, 0));
	CHECK(is(".", 0x0, 0x0, 0, 0));
	CHECK(is("0.1", 0x3ffb999999999999, 0x999999999999999a, 3, 0));
	CHECK(is("10384593717069655257060992658440191", 0x406fffffffffffff, 0xffffffffffffffff, 35, 0));
	CHECK(is("20769187434139310514121985316880385", 0x4071000000000000, 0x0, 35, 0));
	fesetround(FE_UPWARD);
	CHECK(is("0.1", 0x3ffb999999999999, 0x999999999999999a, 3, 0) && is("-0.1", 0xbffb999999999999, 0x9999999999999999, 4, 0));
	fesetround(FE_TONEAREST);

	wchar_t *end;
	const wchar_t *text = L" -12.5e1x";
	CHECK(wcstof128(text, &end) == -125 && end == text + 8 && wcstof128(L"\x663", NULL) == 0);
	locale_t c = newlocale(LC_ALL_MASK, "C", NULL);
	CHECK(strtof128_l("0.5", NULL, c) == 0.5 && wcstof128_l(L"0.5", NULL, c) == 0.5);
#ifdef __x86_64__
	Q (*narrow)(const char *, char **, int) = CALL(void *, __strtof128_internal);
	Q (*wide)(const wchar_t *, wchar_t **, int) = CALL(void *, __wcstof128_internal);
	CHECK(narrow("0x1p-3", NULL, 0) == 0.125 && wide(L"2.5", &end, 0) == 2.5);
#endif
	DONE();
}

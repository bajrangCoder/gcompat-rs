// The names <stdlib.h> uses since glibc 2.38. They accept 0b in base 0 and 2.
#include "check.h"
#include <inttypes.h>
#include <locale.h>
#include <wchar.h>
#define T3(name, T, C, L_)                                                       \
	do {                                                                         \
		T (*f)(const C *, C **, int) = need("__isoc23_" #name);                  \
		C *e;                                                                    \
		CHECK(f(L_("0b101z"), &e, 0) == 5 && *e == 'z');                         \
		CHECK(f(L_(" -0B11"), &e, 2) == (T)-3 && *e == 0);                       \
		CHECK(f(L_("0b2"), &e, 0) == 0 && *e == 'b');                            \
		CHECK(f(L_("0x1f"), &e, 0) == 31 && f(L_("017"), &e, 0) == 15);          \
		CHECK(f(L_("42"), &e, 10) == 42 && f(L_("0b1"), &e, 16) == 0xb1);        \
	} while (0)
#define T4(name, T, C, L_) CHECK(CALL(T (*)(const C *, C **, int, locale_t), __isoc23_##name)(L_("0b11"), NULL, 0, c) == 3)
#define S(x) x
#define W(x) L##x
// Names covered here: __isoc23_strtol __isoc23_strtoll __isoc23_strtoul
// __isoc23_strtoull __isoc23_strtoimax __isoc23_strtoumax __isoc23_wcstol
// __isoc23_wcstoll __isoc23_wcstoul __isoc23_wcstoull __isoc23_wcstoimax
// __isoc23_wcstoumax __isoc23_strtol_l __isoc23_strtoll_l __isoc23_strtoul_l
// __isoc23_strtoull_l __isoc23_wcstol_l __isoc23_wcstoll_l __isoc23_wcstoul_l
// __isoc23_wcstoull_l
int main(void) {
	locale_t c = newlocale(LC_ALL_MASK, "C", (locale_t)0);
	T3(strtol, long, char, S); T3(strtoll, long long, char, S); T3(strtoul, unsigned long, char, S);
	T3(strtoull, unsigned long long, char, S); T3(strtoimax, intmax_t, char, S); T3(strtoumax, uintmax_t, char, S);
	T3(wcstol, long, wchar_t, W); T3(wcstoll, long long, wchar_t, W); T3(wcstoul, unsigned long, wchar_t, W);
	T3(wcstoull, unsigned long long, wchar_t, W); T3(wcstoimax, intmax_t, wchar_t, W); T3(wcstoumax, uintmax_t, wchar_t, W);
	T4(strtol_l, long, char, S); T4(strtoll_l, long long, char, S); T4(strtoul_l, unsigned long, char, S);
	T4(strtoull_l, unsigned long long, char, S); T4(wcstol_l, long, wchar_t, W); T4(wcstoll_l, long long, wchar_t, W);
	T4(wcstoul_l, unsigned long, wchar_t, W); T4(wcstoull_l, unsigned long long, wchar_t, W);
	char *e;
	errno = 0;
	CHECK(CALL(long (*)(const char *, char **, int), __isoc23_strtol)("0b1" "000000000000000000000000000000000000000000000000000000000000000", &e, 0) == __LONG_MAX__ && errno == ERANGE);
	DONE();
}

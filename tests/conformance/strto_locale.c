#include "check.h"
#include <locale.h>
#include <time.h>
#include <wchar.h>
#define N(name, T, C, lit, want) CHECK(CALL(T (*)(const C *, C **, int, locale_t), name)(lit, NULL, 10, c) == (T)want)
#define F(name, T) CHECK(CALL(T (*)(const wchar_t *, wchar_t **, locale_t), name)(L"2.5", NULL, c) == 2.5)
#define Q(name, T, C, lit, want) CHECK(CALL(T (*)(const C *, C **, int), name)(lit, NULL, 10) == (T)want)
#define MIN (-9223372036854775807LL - 1)
int main(void) {
	locale_t c = newlocale(LC_ALL_MASK, "C", (locale_t)0);
	N(strtol_l, long, char, "-12", -12); N(__strtol_l, long, char, "-12", -12);
	N(strtoll_l, long long, char, "-9223372036854775808", MIN); N(__strtoll_l, long long, char, "7", 7);
	N(strtoul_l, unsigned long, char, "12", 12); N(__strtoul_l, unsigned long, char, "12", 12);
	N(strtoull_l, unsigned long long, char, "18446744073709551615", ~0ULL); N(__strtoull_l, unsigned long long, char, "7", 7);
	N(wcstol_l, long, wchar_t, L"-12", -12); N(__wcstol_l, long, wchar_t, L"-12", -12);
	N(wcstoll_l, long long, wchar_t, L"-9223372036854775808", MIN); N(__wcstoll_l, long long, wchar_t, L"7", 7);
	N(wcstoul_l, unsigned long, wchar_t, L"12", 12); N(__wcstoul_l, unsigned long, wchar_t, L"12", 12);
	N(wcstoull_l, unsigned long long, wchar_t, L"18446744073709551615", ~0ULL); N(__wcstoull_l, unsigned long long, wchar_t, L"7", 7);
	F(wcstof_l, float); F(__wcstof_l, float); F(wcstod_l, double); F(__wcstod_l, double);
	F(wcstold_l, long double); F(__wcstold_l, long double);
	Q(strtoq, long long, char, "-3", -3); Q(strtouq, unsigned long long, char, "3", 3);
	Q(wcstoq, long long, wchar_t, L"-3", -3); Q(wcstouq, unsigned long long, wchar_t, L"3", 3);
	struct tm t = {0};
	char b[32];
	CHECK(*strptime_l("2024-03-05", "%Y-%m-%d", &t, c) == 0 && t.tm_mon == 2 && t.tm_mday == 5);
	CHECK(CALL(size_t (*)(char *, size_t, const char *, const struct tm *, locale_t), __strftime_l)(b, sizeof b, "%b %d", &t, c) == 6);
	SAME(b, "Mar 05");
	DONE();
}

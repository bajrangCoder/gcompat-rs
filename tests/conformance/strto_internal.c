// What the inline functions of old <stdlib.h> versions called. The last
// argument asks for digit grouping and is 0 there.
#include "check.h"
#include <wchar.h>
#define F(name, T, C, lit) CHECK(CALL(T (*)(const C *, C **, int), name)(lit, NULL, 0) == 2.5)
#define N(name, T, want) CHECK(CALL(T (*)(const wchar_t *, wchar_t **, int, int), name)(L"-12", NULL, 10, 0) == (T)want)
int main(void) {
	F(__strtof_internal, float, char, "2.5"); F(__strtod_internal, double, char, "2.5"); F(__strtold_internal, long double, char, "2.5");
	F(__wcstof_internal, float, wchar_t, L"2.5"); F(__wcstod_internal, double, wchar_t, L"2.5"); F(__wcstold_internal, long double, wchar_t, L"2.5");
	N(__wcstol_internal, long, -12); N(__wcstoll_internal, long long, -12);
	N(__wcstoul_internal, unsigned long, -12); N(__wcstoull_internal, unsigned long long, -12);
	DONE();
}

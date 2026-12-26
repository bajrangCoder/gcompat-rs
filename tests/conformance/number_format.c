// cflags: -lm -fno-builtin
// Numbers to text: strfrom*, the old ecvt family and printf_size.
#include "check.h"
#include <math.h>
#include <printf.h>
static char b[8192];
#define TEXT(call, want) do { memset(b, 'x', 64); int r_ = call; if (strcmp(b, want) || r_ != (int)strlen(want)) { fprintf(stderr, "line %d: %d \"%s\"\n", __LINE__, r_, b); failures++; } } while (0)
#define FROM(n, T) CALL(int (*)(char *, size_t, const char *, T), n)
#define DIGITS(call, want, point, neg) do { int d = 77, s = 77; const char *r_ = call; if (strcmp(r_, want) || d != point || !!s != neg) { fprintf(stderr, "line %d: \"%s\" %d %d\n", __LINE__, r_, d, s); failures++; } } while (0)
#define FILLS(call, ret, want) do { int d = 77, s = 77; memset(b, 0, 64); int r_ = call; if (r_ != ret || strcmp(b, want)) { fprintf(stderr, "line %d: %d \"%s\" %d %d\n", __LINE__, r_, b, d, s); failures++; } } while (0)
int main(void) {
	TEXT(strfromd(b, 64, "%g", 1.5), "1.5");
	TEXT(strfromd(b, 64, "%.3f", -3.14159), "-3.142");
	TEXT(strfromd(b, 64, "%E", 123456789), "1.234568E+08");
	TEXT(strfromd(b, 64, "%.0f", 2.5), "2");
	TEXT(strfromd(b, 64, "%.2a", 1.5), "0x1.80p+0");
	TEXT(strfromd(b, 64, "%A", 2.5), "0X1.4P+1");
	TEXT(strfromd(b, 64, "%G", INFINITY), "INF");
	TEXT(strfromd(b, 64, "%f", -NAN), "-nan");
	TEXT(strfromd(b, 64, "%.50g", 0.1), "0.1000000000000000055511151231257827021181583404541");
	TEXT(strfromf(b, 64, "%.9g", 0.1f), "0.100000001");
	TEXT(strfroml(b, 64, "%.12g", 0.1L), "0.1");
	CHECK(strfromd(NULL, 0, "%f", 1) == 8 && strfromd(b, 4, "%f", 1.25) == 8 && !strcmp(b, "1.2"));
	TEXT(FROM(strfromf32, float)(b, 64, "%g", 0.5f), "0.5");
	TEXT(FROM(strfromf32x, double)(b, 64, "%g", 0.5), "0.5");
	TEXT(FROM(strfromf64, double)(b, 64, "%g", 0.5), "0.5");
	TEXT(FROM(strfromf64x, _Float64x)(b, 64, "%g", 0.5), "0.5");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%.40g", 0.1f128), "0.1000000000000000000000000000000000048148");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%.3f", -1234.5f128), "-1234.500");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%e", 1e4000f128), "1.000000e+4000");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%.5g", 99999.95f128), "1e+05");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%a", 2.5f128), "0x1.4p+1");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%.1a", 1.96875f128), "0x2.0p+0");
	TEXT(FROM(strfromf128, _Float128)(b, 64, "%G", __builtin_inff128()), "INF");
	// 2^16000 has 4817 digits.
	CHECK(FROM(strfromf128, _Float128)(b, sizeof b, "%f", 0x1p16000f128) == 4824 && !strncmp(b, "3019", 4) && !strcmp(b + 4810, "2469376.000000"));

	DIGITS(ecvt(1.5, 3, &d, &s), "150", 1, 0);
	DIGITS(ecvt(-0.00123, 2, &d, &s), "12", -2, 1);
	DIGITS(ecvt(1.0 / 3, 15, &d, &s), "333333333333333", 0, 0);
	DIGITS(ecvt(0, 3, &d, &s), "000", 1, 0);
	DIGITS(ecvt(9.995, 1, &d, &s), "10", 2, 0);
	DIGITS(ecvt(5, 0, &d, &s), "", 1, 0);
	DIGITS(fcvt(1.5, 3, &d, &s), "1500", 1, 0);
	DIGITS(fcvt(0.00123, 3, &d, &s), "1", -2, 0);
	DIGITS(fcvt(0.00123, 1, &d, &s), "", -1, 0);
	DIGITS(fcvt(0.5, 0, &d, &s), "0", 1, 0);
	DIGITS(fcvt(1234.5, -2, &d, &s), "1200", 4, 0);
	DIGITS(fcvt(0, 2, &d, &s), "000", 1, 0);
	DIGITS(qecvt(1.5L, 20, &d, &s), "15000000000000000000", 1, 0);
	DIGITS(qfcvt(-2.25L, 20, &d, &s), "225000000000000000000", 1, 1);
	FILLS(ecvt_r(-2.5, 3, &d, &s, b, 64), 0, "250");
	FILLS(fcvt_r(2.5, 2, &d, &s, b, 64), 0, "250");
	FILLS(qecvt_r(2.5, 4, &d, &s, b, 64), 0, "2500");
	FILLS(qfcvt_r(2.5, 1, &d, &s, b, 64), 0, "25");
	int d, s;
	CHECK(ecvt_r(2.5, 40, &d, &s, b, 8) == -1 && fcvt_r(2.5, 40, &d, &s, b, 8) == -1);
	errno = 0;
	CHECK(ecvt_r(2.5, 3, &d, &s, NULL, 8) == -1 && errno == EINVAL);
	CHECK(qgcvt(0.00123L, 3, b) == b && !strcmp(b, "0.00123") && !strcmp(qgcvt(1e20L, 1, b), "1e+20"));

	CHECK(register_printf_function('b', printf_size, printf_size_info) == 0 && register_printf_function('B', printf_size, printf_size_info) == 0);
	TEXT(sprintf(b, "%b|%B|%.1b", 1536.0, 1536.0, 1e6), "1.500k|1.536K|976.6k");
	TEXT(sprintf(b, "%12.0B|%-12b|%+B", 1e9, 1023.0, 1e6), "          1G|1023.000    |+1.000M");
	TEXT(sprintf(b, "%012.2b|% .3b", 1536.0, 1e9), "00000001.50k| 953.674m");
	TEXT(sprintf(b, "%b|%8B", INFINITY, NAN), "inf|     nan");
	TEXT(sprintf(b, "%Lb", 12345678.0L), "11.774m");
	DONE();
}

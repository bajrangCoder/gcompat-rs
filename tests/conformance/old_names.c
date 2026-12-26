// cflags: -fno-builtin -Wl,--no-as-needed -lresolv -lm
#include "check.h"
#include <ctype.h>
#include <math.h>
#include <signal.h>
#include <time.h>
static volatile int got;
static void on(int s) { got = s; }
int main(void) {
	CHECK(CALL(double (*)(double), gamma)(0.5) == lgamma(0.5) && CALL(float (*)(float), gammaf)(0.5) == lgammaf(0.5));
	CHECK(CALL(long double (*)(long double), gammal)(0.5) == lgammal(0.5));
	CHECK(CALL(int (*)(int), _tolower)('A') == 'a' && CALL(int (*)(int), _toupper)('a') == 'A');
	CHECK(ssignal(SIGUSR1, on) == SIG_DFL && gsignal(SIGUSR1) == 0 && got == SIGUSR1);
	struct tm t = {.tm_year = 70, .tm_mday = 2}, u = t;
	CHECK(timelocal(&t) == mktime(&u));
	unsigned char b[4];
	CALL(void (*)(uint32_t, unsigned char *), __putlong)(0x01020304, b);
	CHECK(b[0] == 1 && b[3] == 4 && CALL(uint32_t (*)(const unsigned char *), _getlong)(b) == 0x01020304);
	CALL(void (*)(uint16_t, unsigned char *), __putshort)(0x0506, b);
	CHECK(b[0] == 5 && CALL(unsigned (*)(const unsigned char *), _getshort)(b) == 0x0506);
	int (*is)(int, int) = need("isctype"), (*is2)(int, int) = need("__isctype");
	for (int c = -1; c < 128; c++)
		CHECK(!is(c, _ISdigit) == !isdigit(c) && !is2(c, _ISalpha | _ISspace) == !(isalpha(c) || isspace(c)));
	DONE();
}

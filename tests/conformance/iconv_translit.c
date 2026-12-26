#include "check.h"
#include <iconv.h>
#include <locale.h>
static char out[64];
static int error;
static long convert(const char *to, const char *from, const char *s, size_t n) {
	iconv_t c = iconv_open(to, from);
	if (c == (iconv_t)-1) return -9;
	char *in = (char *)s, *o = out;
	size_t left = n, room = sizeof out - 1;
	errno = 0;
	long r = iconv(c, &in, &left, &o, &room);
	error = errno;
	*o = 0;
	CHECK(iconv_close(c) == 0);
	return r;
}
#define TEXT(s) s, strlen(s)
int main(void) {
	setlocale(LC_ALL, "C.UTF-8");
	CHECK(convert("ISO-8859-1", "UTF-8", TEXT("caf\303\251")) == 0 && !strcmp(out, "caf\351"));
	CHECK(convert("UTF-8", "ISO-8859-1", TEXT("caf\351")) == 0 && !strcmp(out, "caf\303\251"));
	CHECK(convert("ASCII", "UTF-8", TEXT("ab\303\251cd")) == -1 && error == EILSEQ && !strcmp(out, "ab"));
	CHECK(convert("ASCII//TRANSLIT", "UTF-8", TEXT("a\342\200\234b\342\200\235")) == 2 && !strcmp(out, "a\"b\""));
	CHECK(convert("ASCII//TRANSLIT", "UTF-8", TEXT("\342\202\254 5 \342\200\246")) == 2 && !strcmp(out, "EUR 5 ..."));
	CHECK(convert("ASCII//TRANSLIT", "UTF-8", TEXT("x\344\270\255")) == 1 && !strcmp(out, "x?"));
	convert("ASCII//IGNORE", "UTF-8", TEXT("ab\303\251cd"));
	SAME(out, "abcd");
	CHECK(convert("UTF-8", "UTF-8", TEXT("ok\377x")) == -1 && error == EILSEQ && !strcmp(out, "ok"));
	CHECK(convert("UTF-8", "UTF-8", TEXT("ok\303")) == -1 && error == EINVAL);
	CHECK(convert("UTF-16LE", "UTF-8", TEXT("a*")) == 0 && !memcmp(out, "a\0*\0", 4));
	CHECK(convert("no-such-charset", "UTF-8", "", 0) == -9 && errno == EINVAL);
	char small[2], *in = "abc", *o = small;
	size_t left = 3, room = 2;
	iconv_t c = iconv_open("ASCII//TRANSLIT", "UTF-8");
	CHECK(iconv(c, &in, &left, &o, &room) == -1 && errno == E2BIG && left == 1 && room == 0);
	iconv(c, NULL, NULL, NULL, NULL);
	iconv_close(c);
	DONE();
}

// The printf family as every program uses it, before and after a conversion
// has been registered.
#include "check.h"
#include <math.h>
#include <printf.h>
#include <stdarg.h>
static int width(FILE *f, const struct printf_info *i, const void *const *a) { return fprintf(f, "<%d>", *(int *)a[0]); }
static int info(const struct printf_info *i, size_t n, int *t, int *s) {
	if (n) t[0] = PA_INT, s[0] = sizeof(int);
	return 1;
}
static char b[256];
static int vs(const char *f, ...) { va_list ap; va_start(ap, f); int r = vsprintf(b, f, ap); va_end(ap); return r; }
static int vsn(size_t n, const char *f, ...) { va_list ap; va_start(ap, f); int r = vsnprintf(b, n, f, ap); va_end(ap); return r; }
static int va(char **p, const char *f, ...) { va_list ap; va_start(ap, f); int r = vasprintf(p, f, ap); va_end(ap); return r; }
static int vd(int d, const char *f, ...) { va_list ap; va_start(ap, f); int r = vdprintf(d, f, ap); va_end(ap); return r; }
static int vf(FILE *o, const char *f, ...) { va_list ap; va_start(ap, f); int r = vfprintf(o, f, ap); va_end(ap); return r; }
static int vp(const char *f, ...) { va_list ap; va_start(ap, f); int r = vprintf(f, ap); va_end(ap); return r; }

static void all(const char *x, const char *one) {
	char f[128], want[128], *p;
	int n, fd[2];
#define FORMAT(rest) (snprintf(f, sizeof f, "%s%s", x, rest), f)
	CHECK(sprintf(b, x, 1) == strlen(one));
	SAME(b, one);
	// Every kind of argument in one call, so that a wrong step shows.
	strcpy(want, one);
	strcat(want, "|-5|     7|0012|abc|ab|z|2.50|1e+10|0x1f|18446744073709551615|-1|3.125|%|");
	strcpy(f, x);
	strcat(f, "|%d|%*d|%.4d|%s|%.*s|%c|%.2f|%g|%#x|%lu|%hhd|%.3Lf|%%|%n");
	n = -1;
	CHECK(sprintf(b, f, 1, -5, 6, 7, 12, "abc", 2, "abc", 'z', 2.5, 1e10, 31, ~0ul, 255, 3.125L, &n) == strlen(want) && n == strlen(want));
	SAME(b, want);
	CHECK(snprintf(b, 4, FORMAT("%s"), 1, "long text") == strlen(one) + 9 && strlen(b) == 3);
	CHECK(vs(x, 1) == strlen(one) && !strcmp(b, one) && vsn(sizeof b, x, 1) == strlen(one) && !strcmp(b, one));
	CHECK(asprintf(&p, x, 1) == strlen(one) && !strcmp(p, one));
	free(p);
	CHECK(va(&p, x, 1) == strlen(one) && !strcmp(p, one));
	free(p);
	pipe(fd);
	CHECK(dprintf(fd[1], x, 1) == strlen(one) && vd(fd[1], x, 1) == strlen(one));
	FILE *o = fdopen(fd[1], "w");
	CHECK(fprintf(o, x, 1) == strlen(one) && vf(o, x, 1) == strlen(one));
	fclose(o);
	n = read(fd[0], b, sizeof b - 1);
	b[n < 0 ? 0 : n] = 0;
	CHECK(n == 4 * strlen(one) && !strncmp(b, one, strlen(one)));
	int st = CHILD(freopen("/dev/null", "w", stdout); _exit(printf(x, 1) + 10 * vp(x, 1)));
	CHECK(WEXITSTATUS(st) == 11 * strlen(one));
	CHECK(snprintf(b, sizeof b, "%2$s %1$s", "a", "b") == 3 && !strcmp(b, "b a"));
}
int main(void) {
	all("%d", "1");
	register_printf_specifier('W', width, info);
	all("%d", "1");
	all("%W", "<1>");
	DONE();
}

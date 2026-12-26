#include "check.h"
#include <printf.h>
struct point { int x, y; };
static int point(FILE *f, const struct printf_info *i, const void *const *a) {
	const struct point *p = *(const struct point **)a[0];
	char b[32];
	int n = snprintf(b, sizeof b, "(%d,%d)", p->x, p->y);
	if (i->alt) n = snprintf(b, sizeof b, "[%d;%d]", p->x, p->y);
	return fprintf(f, i->left ? "%-*s" : "%*s", i->width, b);
}
static int point_args(const struct printf_info *i, size_t n, int *t, int *s) {
	if (n > 0) t[0] = PA_POINTER, s[0] = sizeof(void *);
	return 1;
}
static int twice(FILE *f, const struct printf_info *i, const void *const *a) {
	return fprintf(f, "%.*f", i->prec, 2 * *(const double *)a[0] + (i->is_long ? *(const long *)a[1] : 0));
}
static int twice_args(const struct printf_info *i, size_t n, int *t) {
	if (n > 0) t[0] = PA_DOUBLE;
	if (n > 1 && i->is_long) t[1] = PA_INT | PA_FLAG_LONG;
	return i->is_long ? 2 : 1;
}
int main(void) {
	char b[64];
	int t[8];
	struct point p = {3, 4};
	CHECK(parse_printf_format("%d %*s %.3f %ld %%", 8, t) == 5);
	CHECK(t[0] == PA_INT && t[1] == PA_INT && t[2] == PA_STRING && t[3] == PA_DOUBLE && t[4] == (PA_INT | PA_FLAG_LONG));
	CHECK(register_printf_specifier('P', point, point_args) == 0);
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
	CHECK(register_printf_function('T', twice, twice_args) == 0);
	CHECK(sprintf(b, "%d %P|%8P|%-8P|%#P %s", 1, &p, &p, &p, &p, "end") == 35);
	SAME(b, "1 (3,4)|   (3,4)|(3,4)   |[3;4] end");
	sprintf(b, "%.1T %.0lT %d", 1.25, 2.0, 5L, 7);
	SAME(b, "2.5 9 7");
	CHECK(parse_printf_format("%P%lT", 8, t) == 3 && t[0] == PA_POINTER && t[1] == PA_DOUBLE);
	CHECK(register_printf_specifier(-1, point, point_args) == -1 && errno == EINVAL);
	CHECK(register_printf_specifier('P', NULL, NULL) == 0);
	DONE();
}

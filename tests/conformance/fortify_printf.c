// The checked printf family. The flag before the format asks for %n checks.
#include "check.h"
#include <obstack.h>
#include <stdarg.h>
#include <syslog.h>
#include <wchar.h>
#define obstack_chunk_alloc malloc
#define obstack_chunk_free free

#define V(R, name, PARAMS, ...)              \
	static R t_##name PARAMS {               \
		va_list ap;                          \
		va_start(ap, f);                     \
		R r = ((R (*)())need("__" #name "_chk"))(__VA_ARGS__, ap); \
		va_end(ap);                          \
		return r;                            \
	}
// Names covered here: __vprintf_chk __vfprintf_chk __vsprintf_chk
// __vsnprintf_chk __vasprintf_chk __vdprintf_chk __vwprintf_chk
// __vfwprintf_chk __vswprintf_chk __obstack_vprintf_chk __vsyslog_chk
V(int, vprintf, (const char *f, ...), 1, f)
V(int, vfprintf, (FILE *o, const char *f, ...), o, 1, f)
V(int, vsprintf, (char *d, size_t n, const char *f, ...), d, 1, n, f)
V(int, vsnprintf, (char *d, size_t n, size_t m, const char *f, ...), d, n, 1, m, f)
V(int, vasprintf, (char **d, const char *f, ...), d, 1, f)
V(int, vdprintf, (int d, const char *f, ...), d, 1, f)
V(int, vwprintf, (const wchar_t *f, ...), 1, f)
V(int, vfwprintf, (FILE *o, const wchar_t *f, ...), o, 1, f)
V(int, vswprintf, (wchar_t *d, size_t n, size_t m, const wchar_t *f, ...), d, n, 1, m, f)
V(int, obstack_vprintf, (struct obstack *o, const char *f, ...), o, 1, f)
static void t_vsyslog(int p, const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	CALL(void (*)(int, int, const char *, va_list), __vsyslog_chk)(p, 1, f, ap);
	va_end(ap);
}

int main(void) {
	char b[32], *s;
	wchar_t w[32];
	FILE *null = fopen("/dev/null", "w"), *wnull = fopen("/dev/null", "w");
	int fd = open("/dev/null", O_WRONLY);
	CHECK(CALL(int (*)(int, const char *, ...), __printf_chk)(1, "%s", "") == 0 && t_vprintf("%s", "") == 0);
	CHECK(CALL(int (*)(FILE *, int, const char *, ...), __fprintf_chk)(null, 1, "%d", 123) == 3 && t_vfprintf(null, "%d", 12) == 2);
	CHECK(CALL(int (*)(char *, int, size_t, const char *, ...), __sprintf_chk)(b, 1, 32, "%d", 5) == 1 && b[0] == '5');
	CHECK(t_vsprintf(b, 32, "%d", 6) == 1 && b[0] == '6');
	CHECK(CALL(int (*)(char *, size_t, int, size_t, const char *, ...), __snprintf_chk)(b, 3, 1, 32, "%s", "long") == 4 && !strcmp(b, "lo"));
	CHECK(t_vsnprintf(b, 3, 32, "%s", "text") == 4 && !strcmp(b, "te"));
	CHECK(CALL(int (*)(char **, int, const char *, ...), __asprintf_chk)(&s, 1, "%d", 7) == 1 && !strcmp(s, "7"));
	CHECK(t_vasprintf(&s, "%d", 8) == 1 && !strcmp(s, "8"));
	CHECK(CALL(int (*)(int, int, const char *, ...), __dprintf_chk)(fd, 1, "%d", 7) == 1 && t_vdprintf(fd, "%d", 77) == 2);
	CHECK(CALL(int (*)(FILE *, int, const wchar_t *, ...), __fwprintf_chk)(wnull, 1, L"%d", 7) == 1 && t_vfwprintf(wnull, L"%d", 77) == 2);
	CHECK(CALL(int (*)(wchar_t *, size_t, int, size_t, const wchar_t *, ...), __swprintf_chk)(w, 32, 1, 32, L"%d", 9) == 1 && w[0] == L'9');
	CHECK(t_vswprintf(w, 32, 32, L"%d", 4) == 1 && w[0] == L'4');
	int st = CHILD(dup2(open("/dev/null", O_WRONLY), 1); freopen("/dev/null", "w", stdout);
		_exit(CALL(int (*)(int, const wchar_t *, ...), __wprintf_chk)(1, L"%d", 123) * 10 + t_vwprintf(L"%d", 12)));
	CHECK(WEXITSTATUS(st) == 32);
	struct obstack o;
	obstack_init(&o);
	CHECK(CALL(int (*)(struct obstack *, int, const char *, ...), __obstack_printf_chk)(&o, 1, "%d-", 1) == 2 && t_obstack_vprintf(&o, "%d", 2) == 1);
	obstack_1grow(&o, 0);
	SAME(obstack_finish(&o), "1-2");
	CALL(void (*)(int, int, const char *, ...), __syslog_chk)(LOG_DEBUG, 1, "%s", "test");
	t_vsyslog(LOG_DEBUG, "%s", "test");
	ABORTS(CALL(int (*)(char *, int, size_t, const char *, ...), __sprintf_chk)(b, 1, 3, "%s", "long"));
	ABORTS(t_vsprintf(b, 3, "%s", "long"));
	ABORTS(CALL(int (*)(char *, size_t, int, size_t, const char *, ...), __snprintf_chk)(b, 8, 1, 4, "%s", ""));
	ABORTS(t_vsnprintf(b, 8, 4, "%s", ""));
	ABORTS(CALL(int (*)(wchar_t *, size_t, int, size_t, const wchar_t *, ...), __swprintf_chk)(w, 8, 1, 4, L"x"));
	ABORTS(t_vswprintf(w, 8, 4, L"x"));
	DONE();
}

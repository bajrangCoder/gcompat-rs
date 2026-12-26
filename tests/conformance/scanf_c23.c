// The names <stdio.h> uses for scanf since glibc 2.38.
#include "check.h"
#include <stdarg.h>
#include <wchar.h>
#define V(name, T, C)                                   \
	static int t_##name(T s, const C *f, ...) {         \
		va_list ap;                                     \
		va_start(ap, f);                                \
		int r = CALL(int (*)(T, const C *, va_list), __isoc23_##name)(s, f, ap); \
		va_end(ap);                                     \
		return r;                                       \
	}
// Names covered here: __isoc23_vsscanf __isoc23_vfscanf __isoc23_vswscanf __isoc23_vfwscanf
V(vsscanf, const char *, char)
V(vfscanf, FILE *, char)
V(vswscanf, const wchar_t *, wchar_t)
V(vfwscanf, FILE *, wchar_t)
static int in(const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = CALL(int (*)(const char *, va_list), __isoc23_vscanf)(f, ap);
	va_end(ap);
	return r;
}
static int win(const wchar_t *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = CALL(int (*)(const wchar_t *, va_list), __isoc23_vwscanf)(f, ap);
	va_end(ap);
	return r;
}
static FILE *file(const char *s) {
	FILE *f = tmpfile();
	// Not through the stream: it must stay without orientation.
	write(fileno(f), s, strlen(s));
	lseek(fileno(f), 0, SEEK_SET);
	return f;
}
static void input(const char *s) {
	int fd[2];
	pipe(fd);
	write(fd[1], s, strlen(s));
	close(fd[1]);
	dup2(fd[0], 0);
}
int main(void) {
	int n = 0;
	CHECK(CALL(int (*)(const char *, const char *, ...), __isoc23_sscanf)("5 x", "%d", &n) == 1 && n == 5);
	CHECK(CALL(int (*)(FILE *, const char *, ...), __isoc23_fscanf)(file("6"), "%i", &n) == 1 && n == 6);
	CHECK(CALL(int (*)(const wchar_t *, const wchar_t *, ...), __isoc23_swscanf)(L"0x7", L"%i", &n) == 1 && n == 7);
	CHECK(CALL(int (*)(FILE *, const wchar_t *, ...), __isoc23_fwscanf)(file("8"), L"%d", &n) == 1 && n == 8);
	CHECK(t_vsscanf("9", "%d", &n) == 1 && n == 9);
	CHECK(t_vfscanf(file("10"), "%d", &n) == 1 && n == 10);
	CHECK(t_vswscanf(L"11", L"%d", &n) == 1 && n == 11);
	CHECK(t_vfwscanf(file("12"), L"%d", &n) == 1 && n == 12);
	int st = CHILD({ input("1 2"); int a = 0, b = 0;
		_exit(CALL(int (*)(const char *, ...), __isoc23_scanf)("%d", &a) + in("%d", &b) + a * 10 + b * 100); });
	CHECK(WEXITSTATUS(st) == 212);
	st = CHILD({ input("1 2"); int a = 0, b = 0;
		_exit(CALL(int (*)(const wchar_t *, ...), __isoc23_wscanf)(L"%d", &a) + win(L"%d", &b) + a * 10 + b * 100); });
	CHECK(WEXITSTATUS(st) == 212);
	DONE();
}

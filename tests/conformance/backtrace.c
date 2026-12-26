// cflags: -rdynamic -funwind-tables -fno-omit-frame-pointer -O0
#include "check.h"
#include <execinfo.h>
__attribute__((noinline)) int inner(void **at, int n) { int r = backtrace(at, n); return r; }
__attribute__((noinline)) int outer(void **at, int n) { int r = inner(at, n); return r; }
int main(void) {
	void *at[32];
	int n = outer(at, 32);
	CHECK(n >= 4);
	char **s = backtrace_symbols(at, n);
	CHECK(s && strstr(s[0], "(inner+0x") && strstr(s[1], "(outer+0x") && strstr(s[2], "(main+0x") && strstr(s[2], "[0x"));
	free(s);
	CHECK(outer(at, 2) == 2 && outer(at, 0) == 0);
	int fd[2];
	char b[4096];
	pipe(fd);
	backtrace_symbols_fd(at, 2, fd[1]);
	b[read(fd[0], b, sizeof b - 1)] = 0;
	CHECK(strstr(b, "(inner+0x") && strstr(b, "(outer+0x") && b[strlen(b) - 1] == '\n');
	DONE();
}

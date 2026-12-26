// The _IO_ names that old headers and libstdc++ builds used.
#include "check.h"
#include <stdarg.h>
#define IO(n) ((__typeof__(&n))need("_IO_" #n))

// Names covered here: _IO_fclose _IO_fdopen _IO_feof _IO_ferror _IO_fflush
// _IO_fgetpos _IO_fgets _IO_flockfile _IO_fopen _IO_fprintf _IO_fputs
// _IO_fread _IO_fsetpos _IO_ftrylockfile _IO_funlockfile _IO_fwrite _IO_popen
// _IO_printf _IO_puts _IO_setbuffer _IO_setvbuf _IO_sprintf _IO_sscanf
// _IO_ungetc

static int v(FILE *f, const char *s, ...) {
	va_list ap;
	va_start(ap, s);
	int r = CALL(int (*)(FILE *, const char *, va_list), _IO_vfprintf)(f, s, ap);
	va_end(ap);
	return r;
}
static int vs(char *d, const char *s, ...) {
	va_list ap;
	va_start(ap, s);
	int r = CALL(int (*)(char *, const char *, va_list), _IO_vsprintf)(d, s, ap);
	va_end(ap);
	return r;
}

int main(void) {
	char name[] = "/tmp/ioXXXXXX", b[64];
	close(mkstemp(name));
	FILE *f = IO(fopen)(name, "w+");
	CHECK(f != NULL);
	IO(setbuffer)(f, NULL, 0);
	CHECK(IO(setvbuf)(f, NULL, _IOFBF, 4096) == 0);
	CHECK(IO(fputs)("one\n", f) >= 0 && IO(fwrite)("two\n", 1, 4, f) == 4);
	CHECK(IO(fprintf)(f, "%d\n", 3) == 2 && v(f, "%s\n", "four") == 5);
	CHECK(IO(fflush)(f) == 0);
	rewind(f);
	IO(flockfile)(f);
	CHECK(IO(ftrylockfile)(f) == 0);
	IO(funlockfile)(f);
	IO(funlockfile)(f);
	SAME(IO(fgets)(b, sizeof b, f), "one\n");
	fpos_t p;
	CHECK(CALL(long (*)(FILE *), _IO_ftell)(f) == 4);
	CHECK(IO(fgetpos)(f, &p) == 0 && IO(fread)(b, 1, 3, f) == 3 && !memcmp(b, "two", 3));
	CHECK(IO(fsetpos)(f, &p) == 0 && getc(f) == 't' && IO(ungetc)('T', f) == 'T' && getc(f) == 'T');
	CHECK(CALL(int (*)(FILE *, fpos_t *), _IO_fgetpos64)(f, &p) == 0 && getc(f) == 'w');
	CHECK(CALL(int (*)(FILE *, const fpos_t *), _IO_fsetpos64)(f, &p) == 0 && getc(f) == 'w');
	while (getc(f) != EOF) {}
	CHECK(IO(feof)(f) && !IO(ferror)(f) && IO(fclose)(f) == 0);
	f = IO(fdopen)(open(name, O_RDONLY), "r");
	CHECK(f && getc(f) == 'o');
	fclose(f);
	unlink(name);
	f = IO(popen)("echo hi", "r");
	SAME(fgets(b, sizeof b, f), "hi\n");
	pclose(f);
	int n;
	CHECK(IO(sprintf)(b, "%d", 12) == 2 && IO(sscanf)(b, "%d", &n) == 1 && n == 12);
	CHECK(vs(b, "%c", 'x') == 1 && b[0] == 'x');
	CHECK(IO(printf)("%s", "") == 0 && IO(puts)("") >= 0);
	int fd[2];
	pipe(fd);
	write(fd[1], "line\n", 5);
	dup2(fd[0], 0);
	SAME(CALL(char *(*)(char *), _IO_gets)(b), "line");
	DONE();
}

// What a program sees of its start and its end.
#include "check.h"
#include <limits.h>
#include <sys/auxv.h>
extern void *__libc_stack_end;
extern int __libc_start_main();
static void quick(void *p) { write(*(int *)p, "q", 1); }
static int out;
static void quick0(void) { write(out, "q", 1); }
static void normal(void) { write(out, "n", 1); }
int main(int argc, char **argv) {
	char b[PATH_MAX] = "", line[256] = "", c;
	if (argc == 2 && !strcmp(argv[1], "again")) {
		// A child must see its own arguments and environment only.
		return getenv("LD_PRELOAD") || strcmp(getenv("KEEP"), "1");
	}
	CHECK((void *)&__libc_start_main != NULL);
	CHECK((char *)__libc_stack_end > (char *)&argc && (char *)__libc_stack_end <= (char *)argv);
	readlink("/proc/self/exe", b, sizeof b);
	CHECK(strstr(b, "start_main") && !strcmp(program_invocation_short_name, "start_main"));
	read(open("/proc/self/cmdline", O_RDONLY), line, sizeof line);
	SAME(line, argv[0]);
	CHECK(getauxval(AT_PHDR) && getauxval(AT_ENTRY) && getauxval(AT_RANDOM) && getauxval(AT_EXECFN));
	CHECK(getenv("LD_PRELOAD") == NULL);
	setenv("KEEP", "1", 1);
	char *again[] = {argv[0], "again", NULL};
	CHECK(CHILD(execv(b, again)) == 0);
	int fd[2];
	pipe(fd);
	out = fd[1];
	CHECK(WEXITSTATUS(CHILD(at_quick_exit(quick0); CALL(int (*)(void (*)(void *), void *), __cxa_at_quick_exit)(quick, NULL); at_quick_exit(quick0); _exit(3))) == 3);
	CHILD(atexit(normal); CALL(int (*)(void (*)(void), void *), __cxa_at_quick_exit)(quick0, NULL); quick_exit(0));
	CHECK(read(fd[0], &c, 1) == 1 && c == 'q');
	CHECK(WEXITSTATUS(CHILD(atexit(normal); exit(6))) == 6 && read(fd[0], &c, 1) == 1 && c == 'n');
	DONE();
}

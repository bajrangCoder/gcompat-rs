#include "check.h"
#include <error.h>
static void hook(void) { fputs("hook", stderr); }
int main(int argc, char **argv) {
	extern char *program_invocation_name;
	program_invocation_name = "prog";
	int fd[2];
	char b[256] = "";
	pipe(fd);
	int keep = dup(2);
	dup2(fd[1], 2);
	error(0, ENOENT, "a %d", 1);
	error_at_line(0, 0, "f.c", 7, "b");
	error_one_per_line = 1;
	error_at_line(0, 0, "f.c", 7, "c");
	error_at_line(0, 0, "f.c", 8, "d");
	unsigned count = error_message_count;
	error_print_progname = hook;
	error(0, 0, "e");
	error_print_progname = NULL;
	dup2(keep, 2);
	read(fd[0], b, sizeof b - 1);
	SAME(b, "prog: a 1: No such file or directory\nprog:f.c:7: b\nprog:f.c:7: c\nprog:f.c:8: d\nhooke\n");
	CHECK(count == 4);
	CHECK(WEXITSTATUS(CHILD(error(9, 0, "x"))) == 9);
	DONE();
}

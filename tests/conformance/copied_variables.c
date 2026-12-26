// cflags: -no-pie -fno-pie
// A program that is not position-independent gets its own copy of every library
// variable it names. The library has to use that copy.
#include "check.h"
#include <argp.h>
#include <error.h>
#include <obstack.h>
#include <regex.h>
#include <sys/wait.h>
#define obstack_chunk_alloc never
#define obstack_chunk_free free
extern void *__libc_stack_end;
static void *never(long n) { return NULL; }
static void name(void) { fputs("me", stderr); }
int main(int argc, char **argv) {
	CHECK((char *)__libc_stack_end > (char *)&argc && (char *)__libc_stack_end <= (char *)argv);
	struct re_pattern_buffer b = {0};
	re_syntax_options = RE_SYNTAX_POSIX_EXTENDED;
	CHECK(re_compile_pattern("(a|b)+", 6, &b) == NULL && b.re_nsub == 1);
	CHECK(re_set_syntax(RE_SYNTAX_EMACS) == RE_SYNTAX_POSIX_EXTENDED && re_syntax_options == RE_SYNTAX_EMACS);
	struct obstack o;
	CHECK(WEXITSTATUS(CHILD(obstack_exit_failure = 9; obstack_begin(&o, 100))) == 9);
	struct argp a = {0};
	argp_err_exit_status = 7;
	CHECK(WEXITSTATUS(CHILD(argp_parse(&a, 2, ((char *[]){"p", "--nope", NULL}), 0, NULL, NULL))) == 7);
	argp_program_version = "v 3";
	int fd[2];
	char t[64] = "";
	pipe2(fd, O_NONBLOCK);
	CHILD(dup2(fd[1], 1); argp_parse(&a, 2, ((char *[]){"p", "--version", NULL}), 0, NULL, NULL));
	read(fd[0], t, sizeof t);
	SAME(t, "v 3\n");
	memset(t, 0, sizeof t);
	error_print_progname = name;
	CHILD(dup2(fd[1], 2); error(0, 0, "x"));
	read(fd[0], t, sizeof t);
	CHECK(!strncmp(t, "me", 2) && error_message_count == 0);
	error(0, 0, "one message to stderr is expected here");
	CHECK(error_message_count == 1);
	DONE();
}

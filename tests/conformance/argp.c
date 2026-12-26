#include "check.h"
#include <argp.h>
#include <stdarg.h>
static char log_[512];
static void note(const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	vsnprintf(log_ + strlen(log_), sizeof log_ - strlen(log_), f, ap);
	va_end(ap);
}
static struct argp_option child_options[] = {{"depth", 'd', "N", 0, "How deep to go"}, {0}};
static error_t child_parse(int key, char *arg, struct argp_state *s) {
	if (key == 'd') return note("d=%s ", arg), 0;
	if (key == ARGP_KEY_INIT) return note("child:%s ", (char *)s->input), 0;
	return ARGP_ERR_UNKNOWN;
}
static struct argp child = {child_options, child_parse, NULL, NULL};
static struct argp_child children[] = {{&child, 0, "Child options:", 0}, {0}};
static struct argp_option options[] = {
	{"verbose", 'v', 0, 0, "Produce verbose output"},
	{"output", 'o', "FILE", 0, "Output to FILE instead of standard output"},
	{"level", 'l', "N", OPTION_ARG_OPTIONAL, "Set the level"},
	{"quiet", 'q', 0, 0, "Say nothing"},
	{"silent", 0, 0, OPTION_ALIAS},
	{"hidden", 'h' + 1000, 0, OPTION_HIDDEN, "Not shown"},
	{"only-long", 1001, "WORD", 0, "An option without a short name whose description is long enough to need another line"},
	{0}};
static error_t parse(int key, char *arg, struct argp_state *s) {
	switch (key) {
	case ARGP_KEY_INIT: s->child_inputs[0] = "in"; note("init "); return 0;
	case 'v': note("v "); return 0;
	case 'o': note("o=%s ", arg); return 0;
	case 'l': note("l=%s ", arg ? arg : "-"); return 0;
	case 'q': note("q "); return 0;
	case 1001: note("w=%s ", arg); return 0;
	case ARGP_KEY_ARG:
		if (!strcmp(arg, "bad")) argp_error(s, "bad argument %d", 5);
		if (!strcmp(arg, "fail")) argp_failure(s, 3, ENOENT, "cannot open");
		if (!strcmp(arg, "usage")) argp_usage(s);
		note("%u:%s ", s->arg_num, arg);
		return 0;
	case ARGP_KEY_NO_ARGS: note("none "); return 0;
	case ARGP_KEY_END: note("end "); return 0;
	case ARGP_KEY_SUCCESS: note("ok"); return 0;
	}
	return ARGP_ERR_UNKNOWN;
}
static struct argp argp = {options, parse, "ARG1 [ARG2...]", "Does things.\vMore about it.", children};
static void version(FILE *f, struct argp_state *s) { fprintf(f, "hooked\n"); }

// Runs the parser in a child and gives its output and exit status.
static char *run(int *status, int stream, char *arg) {
	static char out[4096];
	int fd[2];
	pipe(fd);
	fflush(NULL);
	pid_t p = fork();
	if (!p) {
		dup2(open("/dev/null", O_WRONLY), 3 - stream);
		dup2(fd[1], stream);
		char *v[] = {"/path/prog", arg, NULL};
		argp_parse(&argp, arg ? 2 : 1, v, 0, NULL, NULL);
		exit(0);
	}
	close(fd[1]);
	size_t n = 0;
	ssize_t r;
	while ((r = read(fd[0], out + n, sizeof out - 1 - n)) > 0) n += r;
	out[n] = 0;
	close(fd[0]);
	waitpid(p, status, 0);
	*status = WEXITSTATUS(*status);
	return out;
}
static const char *parsed(char **v) {
	int n = 0;
	while (v[n]) n++;
	log_[0] = 0;
	int r = argp_parse(&argp, n, v, ARGP_NO_EXIT | ARGP_NO_ERRS, NULL, NULL);
	if (r) note("error %d", r);
	return log_;
}
#define V(...) ((char *[]){"prog", __VA_ARGS__, NULL})

int main(void) {
	int st;
	SAME(parsed(V("-v", "a", "-ofile", "b", "--output=x", "--output", "y")), "init child:in v o=file o=x o=y 0:a 1:b end ok");
	SAME(parsed(V("-vl", "-l5", "--level=6", "--ver", "--silent", "-d", "3", "--", "-v")), "init child:in v l=- l=5 l=6 v q d=3 0:-v end ok");
	SAME(parsed((char *[]){"prog", NULL}), "init child:in none end ok");
	SAME(parsed(V("--nope")), "init child:in error 22");
	SAME(parsed(V("-o")), "init child:in error 22");
	argp_program_version = "prog 1.0";
	argp_program_bug_address = "<bugs@example.org>";
	SAME(run(&st, 1, "--version"), "prog 1.0\n");
	CHECK(st == 0);
	argp_program_version_hook = version;
	SAME(run(&st, 1, "-V"), "hooked\n");
	SAME(run(&st, 2, "bad"), "prog: bad argument 5\nTry `prog --help' or `prog --usage' for more information.\n");
	CHECK(st == argp_err_exit_status && st == 64);
	SAME(run(&st, 2, "fail"), "prog: cannot open: No such file or directory\n");
	CHECK(st == 3);
	SAME(run(&st, 2, "--nope"), "/path/prog: unrecognized option '--nope'\nTry `prog --help' or `prog --usage' for more information.\n");
	SAME(run(&st, 2, "usage"), "Usage: prog [OPTION...] ARG1 [ARG2...]\nTry `prog --help' or `prog --usage' for more information.\n");
	SAME(run(&st, 1, "--help"),
		"Usage: prog [OPTION...] ARG1 [ARG2...]\n"
		"Does things.\n"
		"\n"
		"  -l, --level[=N]            Set the level\n"
		"      --only-long=WORD       An option without a short name whose description\n"
		"                             is long enough to need another line\n"
		"  -o, --output=FILE          Output to FILE instead of standard output\n"
		"  -q, --quiet, --silent      Say nothing\n"
		"  -v, --verbose              Produce verbose output\n"
		"\n"
		" Child options:\n"
		"  -d, --depth=N              How deep to go\n"
		"\n"
		"  -?, --help                 Give this help list\n"
		"      --usage                Give a short usage message\n"
		"  -V, --version              Print program version\n"
		"\n"
		"Mandatory or optional arguments to long options are also mandatory or optional\n"
		"for any corresponding short options.\n"
		"\n"
		"More about it.\n"
		"\n"
		"Report bugs to <bugs@example.org>.\n");
	CHECK(st == 0);
	SAME(run(&st, 1, "--usage"),
		"Usage: prog [-qv?V] [-l[N]] [-o FILE] [-d N] [--level[=N]] [--only-long=WORD]\n"
		"            [--output=FILE] [--quiet] [--silent] [--verbose] [--depth=N]\n"
		"            [--help] [--usage] [--version] ARG1 [ARG2...]\n");
	// These two print outside of a parse.
	int fd[2];
	char b[1024];
	pipe(fd);
	FILE *o = fdopen(fd[1], "w");
	argp_help(&argp, o, ARGP_HELP_SHORT_USAGE, "tool");
	argp_state_help(NULL, NULL, 0);
	fclose(o);
	b[read(fd[0], b, sizeof b - 1)] = 0;
	SAME(b, "Usage: tool [OPTION...] ARG1 [ARG2...]\n");
	DONE();
}

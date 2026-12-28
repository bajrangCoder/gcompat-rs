// Shared by all tests. A test exits with 0 when every check holds, 1 when one
// fails and 77 when the environment cannot run it.
#pragma once
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <unistd.h>

static int failures;

#define CHECK(c)                                                          \
	do {                                                                  \
		if (!(c)) {                                                       \
			fprintf(stderr, "%s:%d: %s\n", __FILE_NAME__, __LINE__, #c);  \
			failures++;                                                   \
		}                                                                 \
	} while (0)
#define SAME(a, b) CHECK(strcmp((a), (b)) == 0)
#define SKIP(why)                               \
	do {                                        \
		fprintf(stderr, "skipped: %s\n", why);  \
		exit(77);                               \
	} while (0)
#define DONE() return failures != 0

#ifdef __x86_64__
#define FIRST_VERSION "GLIBC_2.2.5"
#else
#define FIRST_VERSION "GLIBC_2.17"
#endif

// Finds a function that headers no longer declare. glibc keeps old names for
// old programs only, under the first version of the architecture.
__attribute__((unused)) static void *need(const char *name) {
	void *p = dlsym(RTLD_DEFAULT, name);
	if (!p) p = dlvsym(RTLD_DEFAULT, name, FIRST_VERSION);
#ifdef __x86_64__
	// Where the -ffast-math names started.
	if (!p) p = dlvsym(RTLD_DEFAULT, name, "GLIBC_2.15");
#endif
	if (!p) {
		fprintf(stderr, "%s: symbol not found\n", name);
		exit(1);
	}
	return p;
}
#define CALL(type, name) ((type)need(#name))

// Runs code in a child process; gives its wait status. Its stderr is dropped.
#define CHILD(...)                               \
	({                                            \
		fflush(NULL);                             \
		int status_ = -1;                         \
		pid_t pid_ = fork();                      \
		if (pid_ == 0) {                          \
			dup2(open("/dev/null", O_WRONLY), 2); \
			__VA_ARGS__;                          \
			_exit(0);                             \
		}                                         \
		waitpid(pid_, &status_, 0);               \
		status_;                                  \
	})
// Without a core dump: some systems pipe it to a handler, and waiting for that
// a few dozen times takes longer than a test may run.
#define ABORTS(...) CHECK(WTERMSIG(CHILD(prctl(PR_SET_DUMPABLE, 0); __VA_ARGS__)) == 6)

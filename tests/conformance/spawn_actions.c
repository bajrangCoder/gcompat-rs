// posix_spawn with what glibc adds to it.
#include "check.h"
#include <fcntl.h>
#include <sched.h>
#include <signal.h>
#include <spawn.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
extern char **environ;
static int run(posix_spawn_file_actions_t *fa, posix_spawnattr_t *at, const char *script) {
	pid_t p;
	int st, r = posix_spawn(&p, "/bin/sh", fa, at, (char *[]){"sh", "-c", (char *)script, 0}, environ);
	if (r) return -r;
	waitpid(p, &st, 0);
	return WIFEXITED(st) ? WEXITSTATUS(st) : 1000 + WTERMSIG(st);
}
// Tells whether the attributes of the parent took effect.
static int child(void) {
	sigset_t m;
	char dir[100];
	sigprocmask(SIG_SETMASK, NULL, &m);
	CHECK(sigismember(&m, SIGTERM) && !sigismember(&m, SIGINT) && signal(SIGINT, SIG_DFL) == SIG_DFL && signal(SIGHUP, SIG_DFL) == SIG_IGN);
	CHECK(getcwd(dir, 100) && !strcmp(dir, "/tmp") && getpgrp() == getpid() && fcntl(7, F_GETFD) == -1);
	DONE();
}
int main(int argc, char **argv) {
	if (argc > 1) return child();
	posix_spawn_file_actions_t fa;
	posix_spawnattr_t at;
	int a = open("/dev/null", O_RDONLY);
	dup2(a, 7);
	dup2(a, 9);
	CHECK(posix_spawn_file_actions_init(&fa) == 0);
	// Actions run in order: 7 closes, and 5 is opened afterwards.
	CHECK(posix_spawn_file_actions_addclosefrom_np(&fa, 3) == 0 && posix_spawn_file_actions_addopen(&fa, 5, "/dev/zero", O_RDONLY, 0) == 0 && posix_spawn_file_actions_adddup2(&fa, 5, 6) == 0);
	CHECK(posix_spawn_file_actions_addclosefrom_np(&fa, -1) == EBADF);
	CHECK(run(&fa, NULL, "[ -e /proc/self/fd/5 ] && [ -e /proc/self/fd/6 ] && [ ! -e /proc/self/fd/7 ] && [ ! -e /proc/self/fd/9 ] && exit 3") == 3);
	CHECK(posix_spawn_file_actions_destroy(&fa) == 0);
	// The other actions and attributes still work together with it.
	posix_spawn_file_actions_init(&fa);
	posix_spawnattr_init(&at);
	// Actions that musl knows as well, with and without a new one.
	int tmp = open("/tmp", O_RDONLY);
	for (int i = 0; i < 2; i++) {
		posix_spawn_file_actions_t old;
		posix_spawn_file_actions_init(&old);
		CHECK(posix_spawn_file_actions_addclose(&old, 9) == 0 && posix_spawn_file_actions_addclose(&old, -1) == EBADF && posix_spawn_file_actions_addfchdir_np(&old, tmp) == 0);
		if (i) posix_spawn_file_actions_addclosefrom_np(&old, 60);
		CHECK(run(&old, NULL, "[ $(pwd) = /tmp ] && [ ! -e /proc/self/fd/9 ] && [ -e /proc/self/fd/7 ] && exit 5") == 5);
		posix_spawn_file_actions_destroy(&old);
	}
	sigset_t m, d;
	sigemptyset(&m);
	sigaddset(&m, SIGTERM);
	sigemptyset(&d);
	sigaddset(&d, SIGINT);
	signal(SIGINT, SIG_IGN);
	signal(SIGHUP, SIG_IGN);
	posix_spawnattr_setflags(&at, POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETPGROUP);
	posix_spawnattr_setsigmask(&at, &m);
	posix_spawnattr_setsigdefault(&at, &d);
	posix_spawnattr_setpgroup(&at, 0);
	CHECK(posix_spawn_file_actions_addclosefrom_np(&fa, 3) == 0 && posix_spawn_file_actions_addchdir_np(&fa, "/tmp") == 0);
	pid_t c;
	int cs = -1;
	CHECK(posix_spawn(&c, "/proc/self/exe", &fa, &at, (char *[]){"spawn_actions", "child", 0}, environ) == 0 && waitpid(c, &cs, 0) == c && cs == 0);
	posix_spawn_file_actions_destroy(&fa);
	// A failing action reports its error and starts nothing.
	posix_spawn_file_actions_init(&fa);
	posix_spawn_file_actions_addclosefrom_np(&fa, 3);
	posix_spawn_file_actions_addopen(&fa, 5, "/no/such", O_RDONLY, 0);
	CHECK(run(&fa, NULL, "exit 0") == -ENOENT);
	posix_spawn_file_actions_destroy(&fa);
	posix_spawn_file_actions_init(&fa);
	CHECK(CALL(int (*)(void *, int), posix_spawn_file_actions_addtcsetpgrp_np)(&fa, -1) == EBADF && CALL(int (*)(void *, int), posix_spawn_file_actions_addtcsetpgrp_np)(&fa, a) == 0);
	CHECK(run(&fa, NULL, "exit 0") == -ENOTTY);
	posix_spawn_file_actions_destroy(&fa);
	// Search in PATH with an action of the new kind.
	posix_spawn_file_actions_init(&fa);
	posix_spawn_file_actions_addclosefrom_np(&fa, 3);
	pid_t p;
	int st = -1;
	CHECK(posix_spawnp(&p, "true", &fa, NULL, (char *[]){"true", 0}, environ) == 0 && waitpid(p, &st, 0) == p && st == 0);
	CHECK(posix_spawnp(&p, "no-such-program", &fa, NULL, (char *[]){"x", 0}, environ) == ENOENT);
	posix_spawn_file_actions_destroy(&fa);

	int (*getcg)(const posix_spawnattr_t *, int *) = CALL(void *, posix_spawnattr_getcgroup_np), (*setcg)(posix_spawnattr_t *, int) = CALL(void *, posix_spawnattr_setcgroup_np);
	int cg = -5;
	posix_spawnattr_init(&at);
	CHECK(getcg(&at, &cg) == 0 && cg == 0 && setcg(&at, a) == 0 && getcg(&at, &cg) == 0 && cg == a);
	posix_spawnattr_setflags(&at, 0x100);
	short flags = 0;
	CHECK(posix_spawnattr_getflags(&at, &flags) == 0 && flags == 0x100);
	// Scheduling, which musl refuses. Every process may ask for the normal policy.
	struct sched_param sp = {0}, back = {.sched_priority = 9};
	int policy = -1;
	posix_spawnattr_t sch;
	posix_spawnattr_init(&sch);
	CHECK(posix_spawnattr_setschedpolicy(&sch, SCHED_OTHER) == 0 && posix_spawnattr_setschedparam(&sch, &sp) == 0 && posix_spawnattr_getschedpolicy(&sch, &policy) == 0 && policy == SCHED_OTHER && posix_spawnattr_getschedparam(&sch, &back) == 0 && back.sched_priority == 0);
	CHECK(posix_spawnattr_setflags(&sch, POSIX_SPAWN_SETSCHEDULER | POSIX_SPAWN_RESETIDS | POSIX_SPAWN_SETSID) == 0 && run(NULL, &sch, "exit 4") == 4);
	sp.sched_priority = 99;
	posix_spawnattr_setschedparam(&sch, &sp);
	CHECK(run(NULL, &sch, "exit 4") == -EINVAL);
	// Not a cgroup directory.
	CHECK(run(NULL, &at, "exit 0") < 0);
	posix_spawnattr_destroy(&at);
	DONE();
}

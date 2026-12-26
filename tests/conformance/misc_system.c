#include "check.h"
#include <gnu/libc-version.h>
#include <grp.h>
#include <limits.h>
#include <mcheck.h>
#include <sched.h>
#include <signal.h>
#include <sys/socket.h>
#include <sys/single_threaded.h>
#include <sys/sysmacros.h>
#include <pthread.h>
#undef sigpause
static void *seen(void *arg) { return (void *)(long)__libc_single_threaded; }
int main(void) {
	int major, minor;
	CHECK(sscanf(gnu_get_libc_version(), "%d.%d", &major, &minor) == 2 && major == 2 && minor >= 17);
	SAME(gnu_get_libc_release(), "stable");
	// It may be 0 at any time; 1 is a promise that no other thread exists.
	pthread_t t;
	void *r;
	pthread_create(&t, NULL, seen, NULL);
	pthread_join(t, &r);
	CHECK(r == NULL);
	dev_t d = gnu_dev_makedev(0x12345, 0x6789a);
	CHECK(gnu_dev_major(d) == 0x12345 && gnu_dev_minor(d) == 0x6789a);
	char b[PATH_MAX], *s = canonicalize_file_name("/usr/../usr");
	SAME(s, "/usr");
	free(s);
	CHECK(canonicalize_file_name("/missing") == NULL);
	chdir("/usr");
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
	SAME(getwd(b), "/usr");
	CHECK(group_member(getegid()) && !group_member(54321));
	CHECK(tmpnam_r(NULL) == NULL && tmpnam_r(b) == b && access(b, F_OK) == -1);
	CHECK(CALL(int (*)(int), __libc_sa_len)(AF_INET) == 16 && CALL(int (*)(int), __libc_sa_len)(AF_INET6) == 28);
	cpu_set_t *set = __sched_cpualloc(1000);
	CHECK(set != NULL);
	CPU_ZERO_S(CPU_ALLOC_SIZE(1000), set);
	CPU_SET_S(999, CPU_ALLOC_SIZE(1000), set);
	CHECK(CPU_COUNT_S(CPU_ALLOC_SIZE(1000), set) == 1);
	__sched_cpufree(set);
	mtrace();
	muntrace();
	char control[CMSG_SPACE(4) * 2] __attribute__((aligned(8))) = {0};
	struct msghdr m = {.msg_control = control, .msg_controllen = sizeof control};
	struct cmsghdr *c = CMSG_FIRSTHDR(&m);
	c->cmsg_len = CMSG_LEN(4);
	struct cmsghdr *n = CALL(struct cmsghdr *(*)(struct msghdr *, struct cmsghdr *), __cmsg_nxthdr)(&m, c);
	CHECK((char *)n == control + CMSG_SPACE(4));
	CHECK(CALL(struct cmsghdr *(*)(struct msghdr *, struct cmsghdr *), __cmsg_nxthdr)(&m, n) == NULL);
	// Both forms wait for a signal: a mask in the first, a number in the second.
	int st = CHILD(sigset_t all; sigfillset(&all); sigprocmask(SIG_BLOCK, &all, NULL); alarm(1);
		CALL(int (*)(int), __xpg_sigpause)(SIGALRM));
	CHECK(WIFSIGNALED(st) && WTERMSIG(st) == SIGALRM);
	st = CHILD(alarm(1); CALL(int (*)(int, int), __sigpause)(0, 0));
	CHECK(WIFSIGNALED(st) && WTERMSIG(st) == SIGALRM);
	DONE();
}

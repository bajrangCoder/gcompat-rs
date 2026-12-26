// cflags: -pthread
// What pthread_attr_t can carry beyond POSIX, and signals with a value.
#include "check.h"
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
static cpu_set_t seen;
static sigset_t blocked;
static volatile int got;
static char stack[1 << 20] __attribute__((aligned(65536)));
static void *look(void *arg) {
	CPU_ZERO(&seen);
	sched_getaffinity(0, sizeof seen, &seen);
	pthread_sigmask(SIG_SETMASK, NULL, &blocked);
	return arg ? __builtin_frame_address(0) : NULL;
}
static void on_signal(int s, siginfo_t *i, void *c) { got = i->si_code == SI_QUEUE && i->si_pid == getpid() ? i->si_value.sival_int : -1; }
static void run(const pthread_attr_t *a, void **r) {
	pthread_t t;
	CHECK(pthread_create(&t, a, look, r) == 0 && pthread_join(t, r) == 0);
}
int main(void) {
	pthread_attr_t a;
	cpu_set_t all, one, out;
	void *r;
	CPU_ZERO(&all);
	CHECK(sched_getaffinity(0, sizeof all, &all) == 0);
	int cpu = 0;
	while (!CPU_ISSET(cpu, &all)) cpu++;
	CPU_ZERO(&one);
	CPU_SET(cpu, &one);
	pthread_attr_init(&a);
	// Not set: every processor.
	CHECK(pthread_attr_getaffinity_np(&a, sizeof out, &out) == 0 && CPU_COUNT(&out) == CPU_SETSIZE);
	CHECK(pthread_attr_setaffinity_np(&a, sizeof one, &one) == 0);
	CHECK(pthread_attr_getaffinity_np(&a, sizeof out, &out) == 0 && CPU_EQUAL(&out, &one));
	run(&a, &r);
	CHECK(CPU_EQUAL(&seen, &one));
	// The attribute can be used again; without a set the thread inherits.
	run(&a, &r);
	CHECK(CPU_EQUAL(&seen, &one));
	CHECK(pthread_attr_setaffinity_np(&a, 0, NULL) == 0);
	run(&a, &r);
	CHECK(CPU_EQUAL(&seen, &all));

	sigset_t m, o;
	sigemptyset(&m);
	sigaddset(&m, SIGUSR2);
	CHECK(pthread_attr_getsigmask_np(&a, &o) == PTHREAD_ATTR_NO_SIGMASK_NP && pthread_attr_setsigmask_np(&a, &m) == 0 && pthread_attr_getsigmask_np(&a, &o) == 0);
	CHECK(sigismember(&o, SIGUSR2) == 1 && sigismember(&o, SIGUSR1) == 0);
	run(&a, &r);
	CHECK(sigismember(&blocked, SIGUSR2) == 1 && sigismember(&blocked, SIGUSR1) == 0);
	CHECK(pthread_attr_setsigmask_np(&a, NULL) == 0);
	run(&a, &r);
	CHECK(sigismember(&blocked, SIGUSR2) == 0);
	CHECK(pthread_attr_setaffinity_np(&a, sizeof one, &one) == 0);
	size_t size = 0;
	int detach = -1;
	CHECK(pthread_attr_setstacksize(&a, 300000) == 0 && pthread_attr_getstacksize(&a, &size) == 0 && size == 300000 && pthread_attr_getdetachstate(&a, &detach) == 0 && detach == PTHREAD_CREATE_JOINABLE);
	CHECK(pthread_attr_destroy(&a) == 0);
	// Asking for a processor that does not exist fails.
	CPU_ZERO(&one);
	CPU_SET(CPU_SETSIZE - 1, &one);
	pthread_attr_init(&a);
	pthread_attr_setaffinity_np(&a, sizeof one, &one);
	pthread_t t;
	CHECK(pthread_create(&t, &a, look, NULL) == EINVAL);
	pthread_attr_destroy(&a);

	// The old way to name a stack: its upper end.
	int (*set)(pthread_attr_t *, void *) = CALL(void *, pthread_attr_setstackaddr), (*get)(const pthread_attr_t *, void **) = CALL(void *, pthread_attr_getstackaddr);
	pthread_attr_init(&a);
	CHECK(pthread_attr_setstacksize(&a, sizeof stack) == 0 && set(&a, stack + sizeof stack) == 0 && get(&a, &r) == 0 && r == stack + sizeof stack);
	run(&a, &r);
	CHECK((char *)r > stack && (char *)r < stack + sizeof stack);

	struct sigaction sa = {.sa_sigaction = on_signal, .sa_flags = SA_SIGINFO};
	sigaction(SIGUSR1, &sa, NULL);
	CHECK(pthread_sigqueue(pthread_self(), SIGUSR1, (union sigval){.sival_int = 77}) == 0 && got == 77);
	CHECK(pthread_sigqueue(pthread_self(), 200, (union sigval){0}) == EINVAL);

	pthread_mutexattr_t ma;
	int ceiling = -1;
	pthread_mutexattr_init(&ma);
	CHECK(pthread_mutexattr_getprioceiling(&ma, &ceiling) == 0 || ceiling == -1);
	CHECK(pthread_mutexattr_setprioceiling(&ma, 1000) == EINVAL);

	// Cancellation cleanup as very old C++ headers write it.
	static int cleaned;
	struct { void (*f)(void *); void *arg; int run; int type; } frame = {.f = (void *)(void (*)(int *))({ void inc(int *p) { ++*p; } inc; }), &cleaned, 1};
	CALL(void (*)(void *), __pthread_cleanup_routine)(&frame);
	frame.run = 0;
	CALL(void (*)(void *), __pthread_cleanup_routine)(&frame);
	CHECK(cleaned == 1);
	DONE();
}

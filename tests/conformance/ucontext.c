#include "check.h"
#include <signal.h>
#include <ucontext.h>
static ucontext_t main_c, a, b;
static char trace[32];
static double kept;
static void fa(int x, long y, int z) {
	double local = x + y / 10.0;
	char s[8];
	sprintf(s, "a%d", z);
	strcat(trace, s);
	swapcontext(&a, &b);
	strcat(trace, "A");
	kept = local;
}
static void fb(void) {
	strcat(trace, "b");
	swapcontext(&b, &a);
	strcat(trace, "never");
}
static void many(int p1, int p2, int p3, int p4, int p5, int p6, int p7, int p8, int p9, int p10) {
	kept = p1 + p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9 * 100 + p10 * 1000;
}
int main(void) {
	static char s1[65536], s2[65536];
	getcontext(&a), getcontext(&b);
	a.uc_stack.ss_sp = s1, a.uc_stack.ss_size = sizeof s1, a.uc_link = &main_c;
	b.uc_stack.ss_sp = s2, b.uc_stack.ss_size = sizeof s2, b.uc_link = NULL;
	makecontext(&a, (void (*)(void))fa, 3, 1, 5L, 3);
	makecontext(&b, fb, 0);
	CHECK(swapcontext(&main_c, &a) == 0);
	SAME(trace, "a3bA");
	CHECK(kept == 1.5);
	getcontext(&a);
	a.uc_stack.ss_sp = s1, a.uc_stack.ss_size = sizeof s1, a.uc_link = &main_c;
	makecontext(&a, (void (*)(void))many, 10, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3);
	swapcontext(&main_c, &a);
	CHECK(kept == 3208);
	volatile int times = 0;
	ucontext_t c;
	getcontext(&c);
	if (++times < 3) setcontext(&c);
	CHECK(times == 3);
	// The signal mask travels with the context.
	sigset_t m, now;
	sigemptyset(&m), sigaddset(&m, SIGUSR1);
	times = 0;
	getcontext(&c);
	if (!times++) {
		sigprocmask(SIG_BLOCK, &m, NULL);
		setcontext(&c);
	}
	sigprocmask(SIG_BLOCK, NULL, &now);
	CHECK(times == 2 && !sigismember(&now, SIGUSR1));
	DONE();
}

// cflags: -pthread
// The main thread's stack as runtimes see it that check for overflow themselves.
// Observed on glibc: the size follows the current soft limit, not what is mapped.
#include "check.h"
#include <pthread.h>
#include <sys/resource.h>
static char *low;
static size_t look(void) {
	pthread_attr_t a;
	void *p = NULL;
	size_t n = 0;
	char here;
	CHECK(pthread_getattr_np(pthread_self(), &a) == 0 && pthread_attr_getstack(&a, &p, &n) == 0);
	CHECK((char *)p < &here && &here < (char *)p + n);
	pthread_attr_destroy(&a);
	low = p;
	return n;
}
static size_t limit(rlim_t soft) {
	struct rlimit r;
	getrlimit(RLIMIT_STACK, &r);
	r.rlim_cur = soft;
	CHECK(setrlimit(RLIMIT_STACK, &r) == 0);
	return look();
}
// Uses the stack down to its reported end.
__attribute__((noinline)) static void fill(void) {
	volatile char page[4096];
	page[0] = 1;
	if ((char *)page > low + 4 * sizeof page) fill();
	page[1] = 1;
}
static void *thread(void *want) {
	size_t n = look();
	CHECK(n >= (size_t)want && n < (size_t)want + (1 << 20));
	// In a child of this thread, the thread's stack is the only one that counts.
	CHECK(CHILD(n = look(); _exit(failures || n >= (size_t)want + (1 << 20))) == 0);
	return NULL;
}
int main(void) {
	const size_t slack = 256 << 10;
	struct rlimit r;
	getrlimit(RLIMIT_STACK, &r);
	size_t n = limit(1 << 20);
	CHECK(n <= 1 << 20 && n > (1 << 20) - slack);
	n = limit(4 << 20);
	CHECK(n <= 4 << 20 && n > (4 << 20) - slack);
	CHECK(CHILD(fill()) == 0);
	if (r.rlim_max == RLIM_INFINITY) CHECK(limit(RLIM_INFINITY) > (8 << 20) - slack);
	limit(4 << 20);
	pthread_attr_t a;
	pthread_t t;
	pthread_attr_init(&a);
	pthread_attr_setstacksize(&a, 2 << 20);
	CHECK(pthread_create(&t, &a, thread, (void *)(2 << 20)) == 0 && pthread_join(t, NULL) == 0);
	DONE();
}

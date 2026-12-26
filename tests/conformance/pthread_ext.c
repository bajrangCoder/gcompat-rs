#include "check.h"
#include <pthread.h>
static int forks;
static void before(void) { forks++; }
int main(void) {
	pthread_rwlockattr_t a;
	int k = -1;
	pthread_rwlockattr_init(&a);
	CHECK(pthread_rwlockattr_getkind_np(&a, &k) == 0 && k == PTHREAD_RWLOCK_PREFER_READER_NP);
	CHECK(pthread_rwlockattr_setkind_np(&a, PTHREAD_RWLOCK_PREFER_READER_NP) == 0);
	CHECK(pthread_rwlockattr_setkind_np(&a, 99) == EINVAL);
	pthread_mutexattr_t m;
	pthread_mutexattr_init(&m);
	CHECK(CALL(int (*)(pthread_mutexattr_t *, int), pthread_mutexattr_setkind_np)(&m, PTHREAD_MUTEX_RECURSIVE_NP) == 0);
	CHECK(CALL(int (*)(const pthread_mutexattr_t *, int *), pthread_mutexattr_getkind_np)(&m, &k) == 0 && k == PTHREAD_MUTEX_RECURSIVE_NP);
	CHECK(CALL(int (*)(void), pthread_yield)() == 0);
	CHECK(CALL(int (*)(void (*)(void), void (*)(void), void (*)(void), void *), __register_atfork)(before, NULL, NULL, NULL) == 0);
	CHILD();
	CHECK(forks == 1);
	DONE();
}

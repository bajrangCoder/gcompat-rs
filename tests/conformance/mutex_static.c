#include "check.h"
#include <pthread.h>
#include <time.h>
static pthread_mutex_t rec = PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP, chk = PTHREAD_ERRORCHECK_MUTEX_INITIALIZER_NP;
static pthread_mutex_t rec2 = PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP, plain = PTHREAD_MUTEX_INITIALIZER;
static void *other(void *m) { return (void *)(long)pthread_mutex_trylock(m); }
static long elsewhere(pthread_mutex_t *m) {
	pthread_t t;
	void *r;
	pthread_create(&t, NULL, other, m);
	pthread_join(t, &r);
	return (long)r;
}
int main(void) {
	alarm(5);
	struct timespec at;
	clock_gettime(CLOCK_REALTIME, &at);
	CHECK(pthread_mutex_lock(&rec) == 0 && pthread_mutex_lock(&rec) == 0 && pthread_mutex_trylock(&rec) == 0);
	CHECK(pthread_mutex_unlock(&rec) == 0 && pthread_mutex_unlock(&rec) == 0 && elsewhere(&rec) == EBUSY);
	CHECK(pthread_mutex_unlock(&rec) == 0 && elsewhere(&rec) == 0);
	CHECK(pthread_mutex_timedlock(&rec2, &at) == 0 && pthread_mutex_timedlock(&rec2, &at) == 0);
	CHECK(pthread_mutex_lock(&chk) == 0 && pthread_mutex_lock(&chk) == EDEADLK);
	CHECK(pthread_mutex_unlock(&chk) == 0 && pthread_mutex_unlock(&chk) == EPERM);
	CHECK(pthread_mutex_trylock(&plain) == 0 && pthread_mutex_trylock(&plain) == EBUSY && pthread_mutex_unlock(&plain) == 0);
	DONE();
}

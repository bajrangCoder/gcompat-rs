// Waits that name their clock. All of them time out after about 50 ms.
#include "check.h"
#include <pthread.h>
#include <semaphore.h>
#include <time.h>
static struct timespec now(clockid_t c, int ms) {
	struct timespec t;
	clock_gettime(c, &t);
	t.tv_nsec += ms * 1000000L;
	t.tv_sec += t.tv_nsec / 1000000000;
	t.tv_nsec %= 1000000000;
	return t;
}
#define TIMES_OUT(call, result)                                                           \
	do {                                                                                  \
		clockid_t clocks[] = {CLOCK_MONOTONIC, CLOCK_REALTIME};                           \
		for (int i = 0; i < 2; i++) {                                                     \
			clockid_t c = clocks[i];                                                      \
			struct timespec start = now(CLOCK_MONOTONIC, 0), at = now(c, 50), end;        \
			CHECK((call) == result);                                                      \
			end = now(CLOCK_MONOTONIC, 0);                                                \
			long ms = (end.tv_sec - start.tv_sec) * 1000 + (end.tv_nsec - start.tv_nsec) / 1000000; \
			CHECK(ms >= 45 && ms < 1000);                                                 \
		}                                                                                 \
	} while (0)
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static int ready;
static void *hold(void *arg) {
	pthread_mutex_lock(&m);
	pthread_rwlock_wrlock(&rw);
	ready = 1;
	usleep(600000);
	pthread_rwlock_unlock(&rw);
	pthread_mutex_unlock(&m);
	return arg;
}
static void *signal_it(void *arg) {
	pthread_mutex_lock(&m);
	ready = 2;
	pthread_cond_signal(&cv);
	pthread_mutex_unlock(&m);
	return arg;
}
int main(void) {
	pthread_t t;
	pthread_mutex_lock(&m);
	TIMES_OUT(pthread_cond_clockwait(&cv, &m, c, &at), ETIMEDOUT);
	pthread_create(&t, NULL, signal_it, NULL);
	struct timespec far = now(CLOCK_MONOTONIC, 5000);
	int r = 0;
	while (ready != 2 && r == 0) r = pthread_cond_clockwait(&cv, &m, CLOCK_MONOTONIC, &far);
	CHECK(r == 0 && ready == 2);
	pthread_mutex_unlock(&m);
	pthread_join(t, NULL);
	ready = 0;
	pthread_create(&t, NULL, hold, &rw);
	while (!*(volatile int *)&ready) usleep(1000);
	TIMES_OUT(pthread_mutex_clocklock(&m, c, &at), ETIMEDOUT);
	TIMES_OUT(pthread_rwlock_clockrdlock(&rw, c, &at), ETIMEDOUT);
	TIMES_OUT(pthread_rwlock_clockwrlock(&rw, c, &at), ETIMEDOUT);
	void *value = NULL;
	TIMES_OUT(pthread_clockjoin_np(t, &value, c, &at), ETIMEDOUT);
	far = now(CLOCK_MONOTONIC, 5000);
	CHECK(pthread_clockjoin_np(t, &value, CLOCK_MONOTONIC, &far) == 0 && value == &rw);
	sem_t s;
	sem_init(&s, 0, 0);
	TIMES_OUT(sem_clockwait(&s, c, &at), -1);
	CHECK(errno == ETIMEDOUT);
	sem_post(&s);
	CHECK(sem_clockwait(&s, CLOCK_MONOTONIC, &far) == 0);
	CHECK(pthread_cond_clockwait(&cv, &m, 99, &far) == EINVAL);
	DONE();
}

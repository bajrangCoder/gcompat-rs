// cflags: -fexceptions
// pthread_cancel reaches handlers that only the unwinder knows.
#include "check.h"
#include <pthread.h>
static int cleaned;
static void clean(void *n) { cleaned += *(int *)n; }
static void *wait_forever(void *arg) {
	int five = 5;
	pthread_cleanup_push(clean, &five);
	for (;;) pause();
	pthread_cleanup_pop(0);
	return arg;
}
int main(void) {
	pthread_t t;
	void *r;
	pthread_create(&t, NULL, wait_forever, NULL);
	usleep(20000);
	pthread_cancel(t);
	CHECK(pthread_join(t, &r) == 0 && r == PTHREAD_CANCELED && cleaned == 5);
	DONE();
}

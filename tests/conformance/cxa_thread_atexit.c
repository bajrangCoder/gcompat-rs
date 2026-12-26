// What C++ calls for the destructor of a thread_local object.
#include "check.h"
#include <pthread.h>
static char order[8];
static void add(void *c) { strncat(order, c, 1); }
static void *run(void *arg) {
	int (*at)(void (*)(void *), void *, void *) = need("__cxa_thread_atexit_impl");
	static void *here = &here;
	at(add, "a", here);
	at(add, "b", here);
	return arg;
}
int main(void) {
	pthread_t t;
	pthread_create(&t, NULL, run, NULL);
	pthread_join(t, NULL);
	SAME(order, "ba");
	DONE();
}

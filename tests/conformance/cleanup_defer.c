// cflags: -pthread -fno-exceptions
#include "check.h"
#include <pthread.h>
static int cleaned, type_inside = -1, type_after = -1;
static void clean(void *p) { cleaned += *(int *)p; }
static void *body(void *arg) {
	static int one = 1, two = 2;
	pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, NULL);
	pthread_cleanup_push_defer_np(clean, &one);
	pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, &type_inside);
	pthread_cleanup_pop_restore_np(1);
	pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, &type_after);
	pthread_cleanup_push_defer_np(clean, &two);
	pthread_exit(NULL);
	pthread_cleanup_pop_restore_np(0);
	return NULL;
}
int main(void) {
	pthread_t t;
	CHECK(pthread_create(&t, NULL, body, NULL) == 0 && pthread_join(t, NULL) == 0);
	CHECK(cleaned == 3 && type_inside == PTHREAD_CANCEL_DEFERRED && type_after == PTHREAD_CANCEL_ASYNCHRONOUS);
	(void)__pthread_register_cancel_defer;
	(void)__pthread_unregister_cancel_restore;
	DONE();
}

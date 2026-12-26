// cflags: -fexceptions
// With -fexceptions, pthread_cleanup_push runs its handler while the stack is
// unwound. These calls connect that with the thread library.
#include "check.h"
#include <pthread.h>
static int cleaned, order;
static void clean(void *n) { cleaned += *(int *)n; order = order * 10 + *(int *)n; }
static void *leave(void *arg) {
	int one = 1, two = 2;
	pthread_cleanup_push(clean, &one);
	pthread_cleanup_push(clean, &two);
	pthread_exit(arg);
	pthread_cleanup_pop(0);
	pthread_cleanup_pop(0);
	return NULL;
}
// Without -fexceptions the headers use these two and __sigsetjmp.
extern void __pthread_register_cancel(__pthread_unwind_buf_t *);
extern void __pthread_unregister_cancel(__pthread_unwind_buf_t *);
extern void __pthread_unwind_next(__pthread_unwind_buf_t *) __attribute__((noreturn));
extern int __sigsetjmp(void *, int);
static void *old_style(void *arg) {
	__pthread_unwind_buf_t b;
	if (__sigsetjmp(b.__cancel_jmp_buf, 0)) {
		cleaned += 100;
		__pthread_unwind_next(&b);
	}
	__pthread_register_cancel(&b);
	if (arg) pthread_exit(NULL);
	__pthread_unregister_cancel(&b);
	return &cleaned;
}
int main(void) {
	pthread_t t;
	void *r;
	pthread_create(&t, NULL, leave, &t);
	CHECK(pthread_join(t, &r) == 0 && r == &t && cleaned == 3 && order == 21);
	pthread_create(&t, NULL, old_style, &t);
	CHECK(pthread_join(t, &r) == 0 && cleaned == 103);
	pthread_create(&t, NULL, old_style, NULL);
	CHECK(pthread_join(t, &r) == 0 && r == &cleaned && cleaned == 103);
	DONE();
}

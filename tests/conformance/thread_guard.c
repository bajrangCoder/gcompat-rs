// cflags: -pthread
// A thread without a guard, as the JVM starts them. Observed on glibc: a mapping
// placed right below such a stack stays separate from it. If the kernel merges the
// two, SELinux takes the new page for a part of the stack and lets nobody make it
// executable, which stops the JVM on Android.
#include "check.h"
#include <pthread.h>
#include <sys/mman.h>
static void area(void *at, uintptr_t *from, uintptr_t *to) {
	FILE *f = fopen("/proc/self/maps", "r");
	char line[512];
	*from = *to = 0;
	while (fgets(line, sizeof line, f)) {
		uintptr_t a, b;
		if (sscanf(line, "%lx-%lx", &a, &b) == 2 && a <= (uintptr_t)at && (uintptr_t)at < b) *from = a, *to = b;
	}
	fclose(f);
}
static void *thread(void *arg) {
	char here;
	uintptr_t from, to;
	pthread_attr_t a;
	void *low = NULL;
	size_t n = 0;
	CHECK(pthread_getattr_np(pthread_self(), &a) == 0 && pthread_attr_getstack(&a, &low, &n) == 0 && n >= 1 << 20);
	pthread_attr_destroy(&a);
	*(volatile char *)low = 1;  // all of it is usable
	area(&here, &from, &to);
	CHECK(from && from <= (uintptr_t)low);
	char *page = mmap((void *)(from - 4096), 4096, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	CHECK(page != MAP_FAILED);
	area(page, &from, &to);
	CHECK(!(from <= (uintptr_t)&here && (uintptr_t)&here < to));
	CHECK(mprotect(page, 4096, PROT_READ | PROT_WRITE | PROT_EXEC) == 0);
	return arg;
}
int main(void) {
	pthread_attr_t a;
	pthread_t t;
	size_t guard = 1;
	void *r = NULL;
	pthread_attr_init(&a);
	CHECK(pthread_attr_setguardsize(&a, 0) == 0 && pthread_attr_setstacksize(&a, 1 << 20) == 0);
	CHECK(pthread_create(&t, &a, thread, &a) == 0 && pthread_join(t, &r) == 0 && r == &a);
	// The attribute itself stays as the program set it.
	CHECK(pthread_attr_getguardsize(&a, &guard) == 0 && guard == 0);
	pthread_attr_destroy(&a);
	DONE();
}

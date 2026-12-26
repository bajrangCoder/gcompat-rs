// Functions that glibc 2.42 to 2.44 added. Skipped on an older glibc; run with
// GLIBC_BASE=debian:sid to check against a new one.
#include "check.h"
#include <arpa/inet.h>
#include <limits.h>
#include <pthread.h>
#include <sys/mman.h>
#include <sys/syscall.h>
static pid_t inside;
static void *thread(void *arg) { inside = gettid(); pause(); return arg; }
int main(void) {
	if (!dlsym(RTLD_DEFAULT, "uabs")) SKIP("needs glibc 2.43");
	CHECK(CALL(unsigned (*)(int), uabs)(INT_MIN) == 2147483648u && CALL(unsigned long (*)(long), ulabs)(-5) == 5);
	CHECK(CALL(unsigned long long (*)(long long), ullabs)(LLONG_MIN) == 1ull << 63 && CALL(uintmax_t (*)(intmax_t), umaxabs)(-7) == 7);
	CALL(void (*)(void *, size_t), free_sized)(malloc(10), 10);
	CALL(void (*)(void *, size_t, size_t), free_aligned_sized)(aligned_alloc(64, 128), 64, 128);
	CHECK(CALL(size_t (*)(const void *), memalignment)((void *)96) == 32 && CALL(size_t (*)(const void *), memalignment)(NULL) == 0);
	char b[32] = "secret";
	CHECK(CALL(void *(*)(void *, int, size_t), memset_explicit)(b, 'x', 6) == b && !strcmp(b, "xxxxxx"));
	CHECK(CALL(void *(*)(void *, int, size_t, size_t), __memset_explicit_chk)(b, 0, 6, 32) == b && !b[0]);
	ABORTS(CALL(void *(*)(void *, int, size_t, size_t), __memset_explicit_chk)(b, 0, 6, 5));
	struct in_addr a;
	CHECK(CALL(int (*)(int, const char *, void *, size_t), __inet_pton_chk)(AF_INET, "10.0.0.1", &a, 4) == 1);
	SAME(CALL(const char *(*)(int, const void *, char *, socklen_t, size_t), __inet_ntop_chk)(AF_INET, &a, b, 20, 32), "10.0.0.1");
	ABORTS(CALL(int (*)(int, const char *, void *, size_t), __inet_pton_chk)(AF_INET, "10.0.0.1", &a, 3));
	ABORTS(CALL(const char *(*)(int, const void *, char *, socklen_t, size_t), __inet_ntop_chk)(AF_INET, &a, b, 33, 32));
	pthread_t t;
	pthread_create(&t, NULL, thread, NULL);
	while (!__atomic_load_n(&inside, __ATOMIC_SEQ_CST)) usleep(1000);
	CHECK(CALL(pid_t (*)(pthread_t), pthread_gettid_np)(t) == inside);
	CHECK(CALL(pid_t (*)(pthread_t), pthread_gettid_np)(pthread_self()) == getpid());
	struct { uint64_t flags, mode, resolve; } how = {O_RDONLY | O_DIRECTORY, 0, 0};
	int fd = CALL(int (*)(int, const char *, void *, size_t), openat2)(AT_FDCWD, "/", &how, sizeof how);
	CHECK(fd >= 0 || errno == ENOSYS || errno == EPERM);
	void *m = mmap(NULL, 4096, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	// Linux 6.10 has it; a container may forbid it.
	if (CALL(int (*)(void *, size_t, unsigned long), mseal)(m, 4096, 0) == 0) CHECK(munmap(m, 4096) == -1 && errno == EPERM);
	else CHECK(errno == ENOSYS || errno == EPERM);
	DONE();
}

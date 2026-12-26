#include "check.h"
#include <sched.h>
#include <signal.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <sys/pidfd.h>
#include <sys/uio.h>
#include <dirent.h>
int main(void) {
	unsigned cpu = 9999, node = 9999;
	CHECK(getcpu(&cpu, &node) == 0 && cpu < 9999 && node < 9999);
	int e = epoll_create1(0), p[2];
	pipe(p);
	struct epoll_event ev = {.events = EPOLLIN, .data.u32 = 7}, got;
	epoll_ctl(e, EPOLL_CTL_ADD, p[0], &ev);
	struct timespec t = {0, 1000000};
	CHECK(epoll_pwait2(e, &got, 1, &t, NULL) == 0 && write(p[1], "x", 1) == 1);
	CHECK(epoll_pwait2(e, &got, 1, &t, NULL) == 1 && got.data.u32 == 7);
	char *argv[] = {"sh", "-c", "exit 6", NULL}, a[] = "/tmp/rnXXXXXX", b[32], buf[4096];
	CHECK(WEXITSTATUS(CHILD(execveat(AT_FDCWD, "/bin/sh", argv, environ, 0))) == 6);
	close(mkstemp(a));
	sprintf(b, "%s.b", a);
	CHECK(renameat2(AT_FDCWD, a, AT_FDCWD, b, RENAME_NOREPLACE) == 0 && access(b, F_OK) == 0 && access(a, F_OK) == -1);
	unlink(b);
	off_t base = 0;
	CHECK(getdirentries(open("/", O_RDONLY | O_DIRECTORY), buf, sizeof buf, &base) > 0);
	// Not every machine has memory protection keys.
	int k = pkey_alloc(0, 0);
	CHECK(k >= 0 || errno == ENOSPC || errno == EINVAL || errno == ENOSYS);
	CHECK(pkey_free(k >= 0 ? k : 1000) == (k >= 0 ? 0 : -1));
	char *m = mmap(NULL, 4096, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	CHECK(pkey_mprotect(m, 4096, PROT_READ | PROT_WRITE, -1) == 0);
	m[0] = 1;
	struct iovec v = {m, 4096};
	CHECK(process_madvise(-1, &v, 1, MADV_COLD, 0) == -1 && (errno == EBADF || errno == EPERM));
	CHECK(process_mrelease(-1, 0) == -1 && (errno == EBADF || errno == EPERM));
	DONE();
}

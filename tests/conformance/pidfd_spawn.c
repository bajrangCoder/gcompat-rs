#include "check.h"
#include <signal.h>
#include <spawn.h>
#include <sys/pidfd.h>
extern char **environ;
int main(void) {
	char *argv[] = {"sh", "-c", "exit 7", NULL};
	int fd = -1;
	siginfo_t i;
	CHECK(pidfd_spawn(&fd, "/bin/sh", NULL, NULL, argv, environ) == 0 && fd >= 0);
	CHECK(waitid(P_PIDFD, fd, &i, WEXITED) == 0 && i.si_status == 7);
	argv[2] = "exec sleep 5";
	CHECK(pidfd_spawnp(&fd, "sh", NULL, NULL, argv, environ) == 0 && pidfd_getpid(fd) > 0);
	CHECK(pidfd_send_signal(fd, SIGKILL, NULL, 0) == 0 && waitid(P_PIDFD, fd, &i, WEXITED) == 0 && i.si_status == SIGKILL);
	CHECK(pidfd_spawn(&fd, "/no/such/file", NULL, NULL, argv, environ) == ENOENT);
	int self = pidfd_open(getpid(), 0), copy = pidfd_getfd(self, 1, 0);
	CHECK(self >= 0 && pidfd_getpid(self) == getpid() && (copy >= 0 || errno == EPERM));
	DONE();
}

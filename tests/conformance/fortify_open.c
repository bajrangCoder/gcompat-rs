#include "check.h"
#include <mqueue.h>
// Opening with O_CREAT but without a mode must end the process.
int main(void) {
	int (*o)(const char *, int) = need("__open_2");
	int (*at)(int, const char *, int) = need("__openat_2");
	mqd_t (*mq)(const char *, int) = need("__mq_open_2");
	int f = o("/", O_RDONLY);
	CHECK(f >= 0 && close(f) == 0 && (f = at(AT_FDCWD, "/", O_RDONLY)) >= 0 && close(f) == 0);
	CHECK(mq("/no-such-queue-here", O_RDONLY) == (mqd_t)-1);
	ABORTS(o("/tmp/never", O_CREAT | O_WRONLY));
	ABORTS(at(AT_FDCWD, "/tmp/never", O_CREAT | O_WRONLY));
	ABORTS(mq("/never", O_CREAT | O_RDONLY));
	CHECK(access("/tmp/never", F_OK) == -1);
	DONE();
}

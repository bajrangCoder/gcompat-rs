#include "check.h"
static void h(int status, void *arg) { write(*(int *)arg, &status, sizeof status); }
int main(void) {
	int fd[2], got[2] = {0};
	pipe(fd);
	CHILD(on_exit(h, &fd[1]); exit(42));
	CHILD(on_exit(h, &fd[1]); exit(3));
	CHECK(read(fd[0], got, sizeof got) == sizeof got && got[0] == 42 && got[1] == 3);
	DONE();
}

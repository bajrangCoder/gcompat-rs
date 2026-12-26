#include "check.h"
#include <linux/close_range.h>
int main(void) {
	int a = dup2(1, 50), b = dup2(1, 51), c = dup2(1, 60);
	CHECK(close_range(50, 51, 0) == 0 && fcntl(a, F_GETFD) == -1 && fcntl(b, F_GETFD) == -1 && fcntl(c, F_GETFD) == 0);
	CHECK(close_range(55, 70, CLOSE_RANGE_CLOEXEC) == 0 && fcntl(c, F_GETFD) == FD_CLOEXEC);
	CHECK(close_range(2, 1, 0) == -1 && errno == EINVAL);
	closefrom(55);
	CHECK(fcntl(c, F_GETFD) == -1 && fcntl(2, F_GETFD) != -1);
	DONE();
}

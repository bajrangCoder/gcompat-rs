// Mounting needs privileges, so this checks that the kernel gets the calls.
#include "check.h"
#include <sys/mount.h>
int main(void) {
	CHECK(fsopen("no-such-fs", 0) == -1 && (errno == ENODEV || errno == EPERM));
	CHECK(fsmount(-1, 0, 0) == -1 && (errno == EBADF || errno == EPERM));
	CHECK(fsconfig(-1, 0, NULL, NULL, 0) == -1 && (errno == EINVAL || errno == EPERM));
	CHECK(fspick(-1, "x", 0) == -1 && (errno == EBADF || errno == EPERM));
	CHECK(move_mount(-1, "x", -1, "y", 0) == -1 && (errno == EBADF || errno == EPERM));
	CHECK(open_tree(-1, "x", 0) == -1 && (errno == EBADF || errno == EPERM));
	struct mount_attr a = {0};
	CHECK(mount_setattr(-1, "x", 0, &a, 1) == -1 && (errno == EINVAL || errno == EPERM));
	DONE();
}

#include "check.h"
#include <assert.h>
int main(void) {
	ABORTS(__assert_perror_fail(ENOENT, "f.c", 3, "fn"));
	// glibc 2.41 crashes in this one; what matters is that it does not return.
	CHECK(WIFSIGNALED(CHILD(CALL(void (*)(const char *, const char *, int), __assert)("x", "f.c", 3))));
	DONE();
}

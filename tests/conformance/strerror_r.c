#include "check.h"
int main(void) {
	char b[64], *s = strerror_r(ENOENT, b, sizeof b);
	SAME(s, "No such file or directory");
	SAME(strerror_r(12345, b, sizeof b), "Unknown error 12345");
	DONE();
}

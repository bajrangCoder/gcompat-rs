#include "check.h"
int main(void) {
	unsigned a = arc4random(), b = arc4random(), all = 0;
	unsigned char buf[300] = {0};
	arc4random_buf(buf, sizeof buf);
	for (int i = 0; i < 300; i++) all |= buf[i];
	CHECK((a != b || arc4random() != b) && all == 255);
	int seen = 0;
	for (int i = 0; i < 2000; i++) {
		unsigned v = arc4random_uniform(5);
		CHECK(v < 5);
		seen |= 1 << v;
	}
	CHECK(seen == 31 && arc4random_uniform(0) == 0 && arc4random_uniform(1) == 0);
	// A forked child must not repeat its parent's numbers.
	int fd[2];
	unsigned mine[4], child[4];
	pipe(fd);
	CHILD(arc4random_buf(child, 16); write(fd[1], child, 16));
	arc4random_buf(mine, 16);
	CHECK(read(fd[0], child, 16) == 16 && memcmp(mine, child, 16));
	DONE();
}

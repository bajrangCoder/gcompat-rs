#include "check.h"
#include <malloc.h>
int main(void) {
	char *p = malloc(300000);
	memset(p, 1, 300000);
	CHECK(mallinfo2().arena > 0);
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
	CHECK(mallinfo().arena > 0);
	int r = malloc_trim(0);
	CHECK(r == 0 || r == 1);
	r = mallopt(M_MMAP_THRESHOLD, 1 << 20);
	CHECK(r == 0 || r == 1);
	free(p);
	p = pvalloc(1);
	CHECK((uintptr_t)p % getpagesize() == 0 && malloc_usable_size(p) >= getpagesize() - 64);
	DONE();
}

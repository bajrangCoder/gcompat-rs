// Rights of a memory protection key. Few machines have them.
#include "check.h"
#include <sys/mman.h>
int main(void) {
	errno = 0;
	CHECK(pkey_get(-1) == -1 && errno == EINVAL && pkey_set(99, 0) == -1 && errno == EINVAL);
	int k = pkey_alloc(0, PKEY_DISABLE_WRITE);
	if (k < 0) SKIP("the processor or the kernel has no protection keys");
	CHECK(pkey_get(k) == PKEY_DISABLE_WRITE && pkey_set(k, PKEY_DISABLE_ACCESS) == 0 && pkey_get(k) == PKEY_DISABLE_ACCESS);
	CHECK(pkey_set(k, 0) == 0 && pkey_get(k) == 0 && pkey_free(k) == 0);
	DONE();
}

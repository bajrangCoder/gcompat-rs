#include "check.h"
#include <link.h>
int main(void) {
	void *h = dlmopen(LM_ID_BASE, "libm.so.6", RTLD_NOW);
	CHECK(h && dlsym(h, "sin"));
	DONE();
}

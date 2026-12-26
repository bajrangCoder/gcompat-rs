#include "check.h"
int main(void) {
	CHECK(dlvsym(RTLD_DEFAULT, "puts", FIRST_VERSION) == dlsym(RTLD_DEFAULT, "puts"));
	CHECK(dlvsym(RTLD_DEFAULT, "no_such_function", FIRST_VERSION) == NULL);
	DONE();
}

// glibc passes main's arguments to every constructor.
#include "check.h"
static int seen;
__attribute__((constructor)) static void early(int argc, char **argv, char **envp) {
	seen = argc == 1 && envp == environ && argv == envp - 2;
}
int main(void) {
	CHECK(seen);
	DONE();
}

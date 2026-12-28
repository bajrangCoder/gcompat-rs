// A library loaded by path satisfies later dependencies on its SONAME, as the
// JVM expects of libjvm.so. The parts are this file compiled again:
// library: a/libgcrs_first.so -DPART=1 -Wl,-soname,libgcrs_first.so
// library: other/libgcrs_first.so -DPART=2 -Wl,-soname,libgcrs_first.so
// library: b/libgcrs_second.so -DPART=3 -Wl,--no-as-needed @/a/libgcrs_first.so
#if PART == 1
int first(void) { return 1; }
#elif PART == 2
int first(void) { return 2; }
#elif PART == 3
int first(void);
int second(void) { return 10 + first(); }
#else
#include "check.h"
#include <limits.h>
static char dir[PATH_MAX];
static void *load(const char *file, int flags) {
	char path[2 * PATH_MAX];
	snprintf(path, sizeof path, "%s/%s", dir, file);
	return dlopen(path, flags);
}
int main(int argc, char **argv) {
	// tests/out/ARCH/bin/conformance/NAME and tests/out/ARCH/lib
	readlink("/proc/self/exe", dir, sizeof dir - 1);
	for (int i = 0; i < 3; i++) *strrchr(dir, '/') = 0;
	strcat(dir, "/lib");
	if (argc == 1) {
		// On its own the second one finds nothing.
		CHECK(load("b/libgcrs_second.so", RTLD_NOW) == NULL && dlerror() != NULL);
		// The search path names another library of that name; the loaded one wins.
		CHECK(CHILD(char path[2 * PATH_MAX]; snprintf(path, sizeof path, "%s/other", dir); setenv("LD_LIBRARY_PATH", path, 1); char *again[] = {argv[0], "again", NULL}; execv("/proc/self/exe", again); _exit(9)) == 0);
	}
	void *a = load("a/libgcrs_first.so", RTLD_NOW | RTLD_LOCAL);
	CHECK(a && dlerror() == NULL);
	CHECK(dlopen("libgcrs_first.so", RTLD_NOW | RTLD_NOLOAD) == a);
	// It stays local.
	CHECK(dlsym(RTLD_DEFAULT, "first") == NULL && dlerror() != NULL);
	void *b = load("b/libgcrs_second.so", RTLD_NOW);
	CHECK(b && dlerror() == NULL);
	int (*second)(void) = b ? dlsym(b, "second") : NULL;
	CHECK(second && second() == 11);
	// Loading by path leaves the search path as it was.
	CHECK(dlopen("libgcrs_second_of_all.so", RTLD_NOW) == NULL && dlerror() != NULL);
	if (argc == 1) CHECK(getenv("LD_LIBRARY_PATH") == NULL);
	DONE();
}
#endif

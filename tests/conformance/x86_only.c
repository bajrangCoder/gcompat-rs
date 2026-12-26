// cflags: -fno-builtin
// System calls that only x86 has.
#include "check.h"
extern int modify_ldt(int, void *, unsigned long) __attribute__((weak));
extern int __arch_prctl(int, unsigned long *) __attribute__((weak));
int main(void) {
#ifndef __x86_64__
	SKIP("x86 only");
#else
	unsigned long at = 0;
	CHECK(__arch_prctl(0x1003, &at) == 0 && at == (unsigned long)__builtin_thread_pointer());
	// Emulators do not have local descriptor tables.
	char table[64];
	errno = 0;
	int n = modify_ldt(0, table, sizeof table);
	CHECK(n == 0 || (n == -1 && errno == ENOSYS));
	DONE();
#endif
}

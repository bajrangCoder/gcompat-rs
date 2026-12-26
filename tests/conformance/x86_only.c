// cflags: -fno-builtin -Wl,--no-as-needed -l:libgcc_s.so.1
// System calls that only x86 has, and the processor description of libgcc_s.
#include "check.h"
extern int modify_ldt(int, void *, unsigned long) __attribute__((weak));
extern int __arch_prctl(int, unsigned long *) __attribute__((weak));
#ifdef __x86_64__
extern int cpu_init(void);
extern unsigned cpu_model[4];
__asm__(".symver cpu_init, __cpu_indicator_init@GCC_4.8.0\n.symver cpu_model, __cpu_model@GCC_4.8.0");
#endif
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
	// Programs from the time of GCC 4.8 use these from libgcc_s. Alpine's does not
	// have them; then the answer is an error and a processor without features.
	int known = cpu_init();
	CHECK(known == 0 ? cpu_model[0] != 0 : known == -1 && !cpu_model[0] && !cpu_model[3]);
	DONE();
#endif
}

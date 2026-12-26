#include "check.h"
#include <setjmp.h>
int main(void) {
	ABORTS(CALL(void (*)(void), __chk_fail)());
	jmp_buf j;
	volatile int n = 0;
	if (setjmp(j) == 0) {
		n = 1;
		CALL(void (*)(jmp_buf, int), __longjmp_chk)(j, 5);
	}
	CHECK(n == 1);
	DONE();
}

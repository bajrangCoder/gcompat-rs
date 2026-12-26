#include "check.h"
#include <signal.h>
int main(void) {
	SAME(strerrorname_np(ENOENT), "ENOENT");
	SAME(strerrorname_np(EHWPOISON), "EHWPOISON");
	SAME(strerrordesc_np(EACCES), "Permission denied");
	CHECK(strerrorname_np(9999) == NULL && strerrordesc_np(-1) == NULL);
	for (int e = 1; e < 134; e++) {
		if (e == 41 || e == 58) continue;
		CHECK(strerrorname_np(e) && strerrorname_np(e)[0] == 'E');
	}
	SAME(sigabbrev_np(SIGSEGV), "SEGV");
	SAME(sigdescr_np(SIGINT), "Interrupt");
	CHECK(sigabbrev_np(0) == NULL && sigabbrev_np(40) == NULL && sigdescr_np(99) == NULL);
	for (int s = 1; s < 32; s++) CHECK(sigabbrev_np(s) && sigdescr_np(s));
	DONE();
}

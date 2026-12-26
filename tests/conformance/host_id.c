// Writes /etc/hostid, so it needs root. musl always answers 0.
#include "check.h"
#include <unistd.h>
int main(void) {
	if (geteuid()) SKIP("needs root");
	unlink("/etc/hostid");
	CHECK(gethostid() != 0 && gethostid() == gethostid());
	CHECK(sethostid(0x12345678) == 0 && gethostid() == 0x12345678);
	CHECK(sethostid(-2) == 0 && gethostid() == -2);
	unlink("/etc/hostid");
	DONE();
}

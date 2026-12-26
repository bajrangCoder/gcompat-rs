// Speeds as constants, before glibc 2.42, and as rates, from 2.42 on.
#include "check.h"
#include <fcntl.h>
#include <pty.h>
#include <termios.h>
#include <unistd.h>
int main(void) {
	struct termios t = {0}, u;
	CHECK(cfsetospeed(&t, B9600) == 0 && cfgetospeed(&t) == B9600);
	CHECK(cfsetispeed(&t, B300) == 0 && cfgetispeed(&t) == B300);
	CHECK(cfsetspeed(&t, B115200) == 0 && cfgetospeed(&t) == B115200 && cfgetispeed(&t) == B115200);
	// Takes rates in every version.
	CHECK(cfsetspeed(&t, 57600) == 0 && cfgetospeed(&t) == B57600);
	int m, s;
	CHECK(openpty(&m, &s, NULL, NULL, NULL) == 0 && tcgetattr(s, &t) == 0 && cfsetspeed(&t, B19200) == 0 && tcsetattr(s, TCSADRAIN, &t) == 0 && tcgetattr(s, &u) == 0 && cfgetospeed(&u) == B19200 && u.c_ospeed == B19200);
	errno = 0;
	CHECK(tcgetattr(-1, &u) == -1 && errno == EBADF && tcsetattr(s, 77, &t) == -1 && errno == EINVAL);
	int file = open("/dev/null", O_RDWR);
	CHECK(tcgetattr(file, &u) == -1 && errno == ENOTTY && tcsetattr(file, 0, &t) == -1 && errno == ENOTTY);
#if __GLIBC_PREREQ(2, 42)
	CHECK(B9600 == 9600 && cfsetospeed(&t, 12345) == 0 && cfgetospeed(&t) == 12345 && t.c_ospeed == 12345);
	CHECK(cfsetispeed(&t, 300) == 0 && cfgetispeed(&t) == 300 && t.c_ispeed == 300);
	CHECK(tcsetattr(s, TCSANOW, &t) == 0 && tcgetattr(s, &u) == 0 && cfgetospeed(&u) == 12345);
	CHECK(cfsetbaud(&t, 9600) == 0 && cfgetobaud(&t) == 9600 && cfgetibaud(&t) == 9600);
	CHECK(cfsetobaud(&t, 777) == 0 && cfsetibaud(&t, 888) == 0 && cfgetobaud(&t) == 777 && cfgetibaud(&t) == 888);
#endif
	DONE();
}

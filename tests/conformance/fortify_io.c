// Checked system calls and stream reads.
#include "check.h"
#include <limits.h>
#include <poll.h>
#include <pty.h>
#include <signal.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <time.h>
#include <wchar.h>
static FILE *file(const char *s) {
	FILE *f = tmpfile();
	// Not through the stream: it must stay without orientation.
	write(fileno(f), s, strlen(s));
	lseek(fileno(f), 0, SEEK_SET);
	return f;
}
int main(void) {
	char b[PATH_MAX], small[4];
	wchar_t w[16];
	ssize_t (*rd)(int, void *, size_t, size_t) = need("__read_chk");
	ssize_t (*pr)(int, void *, size_t, off_t, size_t) = need("__pread_chk");
	ssize_t (*pr64)(int, void *, size_t, off_t, size_t) = need("__pread64_chk");
	int f = open("/proc/self/exe", O_RDONLY);
	CHECK(rd(f, b, 4, 4) == 4 && !memcmp(b, "\177ELF", 4) && pr(f, b, 3, 1, 4) == 3 && pr64(f, b, 3, 1, 4) == 3 && b[0] == 'E');
	ABORTS(rd(f, small, 5, 4));
	ABORTS(pr(f, small, 5, 0, 4));
	ABORTS(pr64(f, small, 5, 0, 4));
	int sv[2];
	socketpair(AF_UNIX, SOCK_DGRAM, 0, sv);
	ssize_t (*rc)(int, void *, size_t, size_t, int) = need("__recv_chk");
	ssize_t (*rf)(int, void *, size_t, size_t, int, struct sockaddr *, socklen_t *) = need("__recvfrom_chk");
	send(sv[0], "ab", 2, 0), send(sv[0], "cd", 2, 0);
	CHECK(rc(sv[1], b, 4, 4, 0) == 2 && b[0] == 'a' && rf(sv[1], b, 4, 4, 0, NULL, NULL) == 2 && b[0] == 'c');
	ABORTS(rc(sv[1], small, 5, 4, MSG_DONTWAIT));
	ABORTS(rf(sv[1], small, 5, 4, MSG_DONTWAIT, NULL, NULL));
	struct pollfd p = {.fd = sv[0], .events = POLLOUT};
	int (*po)(struct pollfd *, nfds_t, int, size_t) = need("__poll_chk");
	int (*pp)(struct pollfd *, nfds_t, const struct timespec *, const sigset_t *, size_t) = need("__ppoll_chk");
	struct timespec zero = {0};
	CHECK(po(&p, 1, 0, sizeof p) == 1 && pp(&p, 1, &zero, NULL, sizeof p) == 1);
	ABORTS(po(&p, 2, 0, sizeof p));
	ABORTS(pp(&p, 2, &zero, NULL, sizeof p));
	long (*fd)(long) = need("__fdelt_chk"), (*fw)(long) = need("__fdelt_warn");
	CHECK(fd(65) == 1 && fw(130) == 2);
	ABORTS(fd(FD_SETSIZE));
	ABORTS(fw(-1));

	char *(*fg)(char *, size_t, int, FILE *) = need("__fgets_chk"), *(*fgu)(char *, size_t, int, FILE *) = need("__fgets_unlocked_chk");
	size_t (*fr)(void *, size_t, size_t, size_t, FILE *) = need("__fread_chk"), (*fru)(void *, size_t, size_t, size_t, FILE *) = need("__fread_unlocked_chk");
	wchar_t *(*fgw)(wchar_t *, size_t, int, FILE *) = need("__fgetws_chk"), *(*fgwu)(wchar_t *, size_t, int, FILE *) = need("__fgetws_unlocked_chk");
	FILE *t = file("1\n2\nabcdef");
	SAME(fg(b, 8, 8, t), "1\n");
	SAME(fgu(b, 8, 8, t), "2\n");
	CHECK(fr(b, 8, 1, 3, t) == 3 && !memcmp(b, "abc", 3) && fru(b, 8, 1, 3, t) == 3 && !memcmp(b, "def", 3));
	t = file("x\ny\n");
	CHECK(!wcscmp(fgw(w, 16, 16, t), L"x\n") && !wcscmp(fgwu(w, 16, 16, t), L"y\n"));
	ABORTS(fg(small, 4, 10, file("longer line")));
	ABORTS(fgu(small, 4, 10, file("longer line")));
	ABORTS(fr(small, 4, 1, 5, file("longer line")));
	ABORTS(fru(small, 4, 1, 5, file("longer line")));
	ABORTS(fgw(w, 2, 10, file("longer line")));
	ABORTS(fgwu(w, 2, 10, file("longer line")));
	int in[2];
	pipe(in);
	write(in[1], "typed\n", 6);
	dup2(in[0], 0);
	SAME(CALL(char *(*)(char *, size_t), __gets_chk)(b, 16), "typed");
	write(in[1], "typed\n", 6);
	ABORTS(CALL(char *(*)(char *, size_t), __gets_chk)(small, 4));

	ssize_t (*rl)(const char *, char *, size_t, size_t) = need("__readlink_chk");
	ssize_t (*rla)(int, const char *, char *, size_t, size_t) = need("__readlinkat_chk");
	CHECK(rl("/proc/self/exe", b, 99, 99) > 0 && b[0] == '/' && rla(AT_FDCWD, "/proc/self/exe", b, 99, 99) > 0);
	ABORTS(rl("/proc/self/exe", small, 5, 4));
	ABORTS(rla(AT_FDCWD, "/proc/self/exe", small, 5, 4));
	char *(*rp)(const char *, char *, size_t) = need("__realpath_chk");
	SAME(rp("/usr/..", b, sizeof b), "/");
	ABORTS(rp("/", small, 4));
	chdir("/usr");
	SAME(CALL(char *(*)(char *, size_t, size_t), __getcwd_chk)(b, 99, 99), "/usr");
	SAME(CALL(char *(*)(char *, size_t), __getwd_chk)(b, sizeof b), "/usr");
	ABORTS(CALL(char *(*)(char *, size_t, size_t), __getcwd_chk)(small, 5, 4));
	CHECK(CALL(size_t (*)(int, char *, size_t, size_t), __confstr_chk)(_CS_PATH, b, 99, 99) > 0 && b[0] == '/');
	ABORTS(CALL(size_t (*)(int, char *, size_t, size_t), __confstr_chk)(_CS_PATH, small, 5, 4));
	gid_t g[64];
	CHECK(CALL(int (*)(int, gid_t *, size_t), __getgroups_chk)(64, g, sizeof g) == getgroups(0, NULL));
	ABORTS(CALL(int (*)(int, gid_t *, size_t), __getgroups_chk)(64, g, 4));
	CHECK(CALL(int (*)(char *, size_t, size_t), __gethostname_chk)(b, 99, 99) == 0);
	CHECK(CALL(int (*)(char *, size_t, size_t), __getdomainname_chk)(b, 99, 99) == 0);
	ABORTS(CALL(int (*)(char *, size_t, size_t), __gethostname_chk)(small, 5, 4));
	ABORTS(CALL(int (*)(char *, size_t, size_t), __getdomainname_chk)(small, 5, 4));
	CHECK(CALL(int (*)(char *, size_t, size_t), __getlogin_r_chk)(b, 99, 99) >= 0);
	ABORTS(CALL(int (*)(char *, size_t, size_t), __getlogin_r_chk)(small, 5, 4));
	int m = posix_openpt(O_RDWR | O_NOCTTY);
	grantpt(m), unlockpt(m);
	CHECK(CALL(int (*)(int, char *, size_t, size_t), __ptsname_r_chk)(m, b, 99, 99) == 0 && !strncmp(b, "/dev/pts/", 9));
	int s = open(b, O_RDWR | O_NOCTTY);
	CHECK(CALL(int (*)(int, char *, size_t, size_t), __ttyname_r_chk)(s, b, 99, 99) == 0 && !strncmp(b, "/dev/pts/", 9));
	ABORTS(CALL(int (*)(int, char *, size_t, size_t), __ptsname_r_chk)(m, small, 5, 4));
	ABORTS(CALL(int (*)(int, char *, size_t, size_t), __ttyname_r_chk)(s, small, 5, 4));
	DONE();
}

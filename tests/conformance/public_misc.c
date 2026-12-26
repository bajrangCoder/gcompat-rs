// cflags: -Wl,--no-as-needed -lm -lresolv
// Small functions of many headers.
#include "check.h"
#include <dirent.h>
#include <fcntl.h>
#include <float.h>
#include <fmtmsg.h>
#include <locale.h>
#include <math.h>
#include <netdb.h>
#include <signal.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/timex.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <uchar.h>
#include <unistd.h>
#include <utmp.h>
#include <utmpx.h>
#include <wchar.h>
#define F(n, ...) CALL(int (*)(__VA_ARGS__), n)
#define NOSYS(call) (errno = 0, (call) == -1 && errno == ENOSYS)
static int hits, value;
static void on_signal(int s) { hits++; }
static int dotless(const struct dirent *d) { return d->d_name[0] != '.'; }
static void messages(void) {
	int save = dup(2), p[2];
	char b[400] = "";
	pipe(p);
	dup2(p[1], 2);
	int r1 = addseverity(9, "NINE"), r2 = fmtmsg(MM_PRINT, "a:b", 9, "text", "act", "tag:1"), r3 = fmtmsg(MM_PRINT, "a:b", MM_ERROR, "text", MM_NULLACT, MM_NULLTAG);
	int r4 = addseverity(9, NULL), r5 = fmtmsg(MM_PRINT, "a:b", 9, "text", "act", "tag:1"), r6 = addseverity(3, "x"), r7 = addseverity(12, NULL), r8 = fmtmsg(MM_PRINT, "nocolon", MM_INFO, "x", "y", "z");
	int r9 = fmtmsg(MM_PRINT, MM_NULLLBL, MM_NOSEV, "only", MM_NULLACT, MM_NULLTAG);
	dup2(save, 2);
	close(p[1]);
	read(p[0], b, sizeof b - 1);
	CHECK(r1 == MM_OK && r2 == MM_OK && r3 == MM_OK && r4 == MM_OK && r5 == MM_NOTOK && r6 == MM_NOTOK && r7 == MM_NOTOK && r8 == MM_NOTOK && r9 == MM_OK);
	if (strcmp(b, "a:b: NINE: text\nTO FIX: act  tag:1\na:b: ERROR: text\nonly\n")) fprintf(stderr, "fmtmsg wrote <%s>\n", b), failures++;
}
static void eight(void) {
	setlocale(LC_ALL, "C.UTF-8");
	size_t (*in)(unsigned char *, const char *, size_t, mbstate_t *) = CALL(void *, mbrtoc8), (*out)(char *, unsigned char, mbstate_t *) = CALL(void *, c8rtomb);
	mbstate_t st = {0};
	unsigned char c = 0;
	char b[8];
	const char *euro = "\xe2\x82\xac";
	CHECK(in(&c, euro, 3, &st) == 3 && c == 0xe2 && in(&c, euro, 3, &st) == (size_t)-3 && c == 0x82 && in(&c, "", 0, &st) == (size_t)-3 && c == 0xac);
	CHECK(in(&c, euro, 1, &st) == (size_t)-2 && in(&c, euro + 1, 2, &st) == 2 && c == 0xe2 && in(&c, "", 1, &st) == (size_t)-3 && in(&c, "", 1, &st) == (size_t)-3);
	CHECK(in(&c, "", 1, &st) == 0 && in(&c, "a", 1, &st) == 1 && c == 'a' && in(NULL, NULL, 0, &st) == 0);
	errno = 0;
	CHECK(in(&c, "\xff", 1, &st) == (size_t)-1 && errno == EILSEQ);
	memset(&st, 0, sizeof st);
	CHECK(out(b, 0xe2, &st) == 0 && out(b, 0x82, &st) == 0 && out(b, 0xac, &st) == 3 && !memcmp(b, euro, 3) && out(b, 'a', &st) == 1 && b[0] == 'a');
	CHECK(out(NULL, 0, &st) == 1);
	static const unsigned char bad[][2] = {{0x82, 0}, {0xc0, 0}, {0xf5, 0}, {0xe2, 'a'}, {0xe0, 0x80}, {0xed, 0xa0}, {0xf4, 0x90}};
	for (int i = 0; i < 7; i++) {
		memset(&st, 0, sizeof st);
		errno = 0;
		size_t r = out(b, bad[i][0], &st);
		if (r != (size_t)-1 && bad[i][1]) r = out(b, bad[i][1], &st);
		CHECK(r == (size_t)-1 && errno == EILSEQ);
	}
}
int main(void) {
	CHECK(NOSYS(F(chflags, const char *, long)("/tmp", 0)) && NOSYS(F(fchflags, int, long)(0, 0)) && NOSYS(F(revoke, const char *)("/tmp")));
	CHECK(NOSYS(F(setlogin, const char *)("x")) && NOSYS(F(gtty, int, void *)(0, &value)) && NOSYS(F(stty, int, void *)(0, &value)));
	CHECK(dysize(1900) == 365 && dysize(2000) == 366 && dysize(2023) == 365);
	CHECK(wcschrnul(L"abc", 'c')[0] == 'c' && wcschrnul(L"abc", 'x')[0] == 0);
	CHECK(CALL(pid_t (*)(pid_t), __bsd_getpgrp)(getpid()) == getpgrp());
	CALL(void (*)(void *, void *), __cyg_profile_func_enter)(NULL, NULL);
	CALL(void (*)(void *, void *), __cyg_profile_func_exit)(NULL, NULL);
	CALL(void (*)(void *), aio_init)((int[16]){1, 1});
	locale_t c = newlocale(LC_ALL_MASK, "C", 0);
	CHECK(F(__isascii_l, int, locale_t)('a', c) && !F(__isascii_l, int, locale_t)(200, c) && F(__toascii_l, int, locale_t)(0xe1, c) == 0x61);
	CHECK(F(__wcscasecmp_l, const wchar_t *, const wchar_t *, locale_t)(L"aB", L"Ab", c) == 0);
	char b[200];
	CHECK(CALL(ssize_t (*)(char *, size_t, locale_t, const char *, ...), __strfmon_l)(b, 200, c, "%!.2n", 1.5) == 4 && !strcmp(b, "1.50"));

	char enc[32];
	unsigned char dec[32];
	int (*ntop)(const unsigned char *, size_t, char *, size_t) = CALL(void *, __b64_ntop), (*pton)(const char *, unsigned char *, size_t) = CALL(void *, __b64_pton);
	CHECK(ntop((void *)"hello", 5, enc, 32) == 8 && !strcmp(enc, "aGVsbG8=") && ntop((void *)"hello", 5, enc, 8) == -1 && ntop((void *)"abcd", 4, enc, 32) == 8 && !strcmp(enc, "YWJjZA=="));
	CHECK(pton(" aGVs\nbG8= ", dec, 32) == 5 && !memcmp(dec, "hello", 5) && pton("aGVsbG8=", dec, 4) == -1 && pton("aGVsbG8", dec, 32) == -1 && pton("a*==", dec, 32) == -1 && pton("aGVsbG8=", NULL, 0) == 5);

	struct timespec t = {9, 9}, want;
	CHECK(timespec_getres(&t, TIME_UTC) == TIME_UTC && !clock_getres(CLOCK_REALTIME, &want) && t.tv_nsec == want.tv_nsec && t.tv_sec == 0);
	CHECK(timespec_getres(NULL, TIME_UTC) == TIME_UTC && timespec_getres(&t, 0) == 0 && timespec_getres(&t, 1000) == 0);
	struct ntptimeval nt;
	struct timex tx = {0};
	CHECK(ntp_gettime(&nt) >= 0 && llabs(nt.time.tv_sec - time(0)) < 3 && CALL(int (*)(struct ntptimeval *), ntp_gettimex)(&nt) >= 0 && ntp_adjtime(&tx) >= 0);

	b[0] = 0;
	CHECK(F(getpw, int, char *)(0, b) == 0 && !strncmp(b, "root:", 5) && strstr(b, ":0:0:") && strchr(b + 5, '/') && !strchr(b, '\n') && F(getpw, int, char *)(54321, b) == -1);
	int fd = getpt();
	CHECK(fd >= 0 && ptsname(fd) && !strncmp(ptsname(fd), "/dev/pts/", 9));
	int s = socket(AF_UNIX, SOCK_STREAM, 0);
	CHECK(isfdtype(s, S_IFSOCK) == 1 && isfdtype(s, S_IFREG) == 0 && isfdtype(-1, S_IFSOCK) == -1);
	errno = 0;
	CHECK(F(bindresvport, int, void *)(s, NULL) == -1 && errno != ENOSYS);
	int u = socket(AF_INET, SOCK_DGRAM, 0);
	struct { sa_family_t f; in_port_t port; char rest[12]; } in = {AF_INET};
	socklen_t len = sizeof in;
	CHECK(F(bindresvport, int, void *)(u, &in) == 0 && getsockname(u, (void *)&in, &len) == 0 && ntohs(in.port) >= 512 && ntohs(in.port) < 1024);

	CHECK(sigblock(sigmask(SIGUSR1)) == 0 && siggetmask() == sigmask(SIGUSR1) && sigsetmask(0) == sigmask(SIGUSR1) && siggetmask() == 0);
	sighandler_t (*sysv)(int, sighandler_t) = CALL(void *, sysv_signal);
	CHECK(sysv(SIGUSR1, on_signal) == SIG_DFL);
	struct sigaction sa;
	sigaction(SIGUSR1, NULL, &sa);
	CHECK((sa.sa_flags & (SA_RESETHAND | SA_NODEFER)) == (SA_RESETHAND | SA_NODEFER) && !(sa.sa_flags & SA_RESTART));
	CHECK(tgkill(getpid(), gettid(), SIGUSR1) == 0 && hits == 1 && tgkill(getpid(), 99999999, 0) == -1);
	errno = 0;
	CHECK(sysv(99, on_signal) == SIG_ERR && errno == EINVAL);

	struct rlimit rl;
	CHECK(NOSYS(F(sigreturn, void *)(NULL)));
	CHECK(F(vlimit, int, int)(5, 4096) == 0 && getrlimit(RLIMIT_CORE, &rl) == 0 && rl.rlim_cur == 4096);
	struct dirent **list = NULL;
	mkdir("/tmp/gcrs-scan", 0755);
	int dir = open("/tmp", O_RDONLY | O_DIRECTORY);
	close(openat(dir, "gcrs-scan/b", O_CREAT | O_WRONLY, 0600));
	close(openat(dir, "gcrs-scan/a", O_CREAT | O_WRONLY, 0600));
	CHECK(scandirat(dir, "gcrs-scan", &list, dotless, alphasort) == 2 && !strcmp(list[0]->d_name, "a") && !strcmp(list[1]->d_name, "b"));
	CHECK(scandirat64(dir, "gcrs-scan", (void *)&list, NULL, NULL) == 4 && scandirat(dir, "none", &list, NULL, NULL) == -1 && errno == ENOENT);

	struct utmpx ux = {.ut_type = 7, .ut_user = "me"};
	struct utmp uu = {0};
	F(getutmp, void *, void *)(&ux, &uu);
	CHECK(uu.ut_type == 7 && !strcmp(uu.ut_user, "me"));
	memset(&ux, 0, sizeof ux);
	F(getutmpx, void *, void *)(&uu, &ux);
	CHECK(ux.ut_type == 7 && !strcmp(ux.ut_user, "me"));

	const char *const *herr = CALL(void *, h_errlist);
	CHECK(*CALL(int *, h_nerr) == 5 && !strcmp(herr[1], "Unknown host"));
	CHECK(!strcmp(CALL(char *, _nl_default_dirname), "/usr/share/locale") && !strcmp(CALL(char *, _libc_intl_domainname), "libc") && *CALL(int *, _nl_msg_cat_cntr) >= 0);
	CHECK(*CALL(unsigned short *, __fpu_control) == (sizeof(long double) == 16 && LDBL_MANT_DIG == 64 ? 0x37f : 0));
	setenv("DATEMSK", "/tmp/gcrs-datemsk", 1);
	FILE *f = fopen("/tmp/gcrs-datemsk", "w");
	fputs("%Y-%m-%d\n", f);
	fclose(f);
	struct tm tm;
	CHECK(getdate_r("2024-02-29", &tm) == 0 && tm.tm_mon == 1 && tm.tm_mday == 29 && getdate_r("nonsense", &tm) == 7);
	messages();
	eight();
	CALL(void (*)(void), __libc_freeres)();
	pid_t pid = fork();
	if (!pid) {
		f = fopen("/tmp/gcrs-close", "w");
		fputs("kept", f);
		_exit(fcloseall());
	}
	int st;
	struct stat sb;
	waitpid(pid, &st, 0);
	CHECK(st == 0 && stat("/tmp/gcrs-close", &sb) == 0 && sb.st_size == 4);
	DONE();
}

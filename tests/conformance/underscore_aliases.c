// Second names with underscores. Each is called once with a visible effect.
// Names covered here:
// __adjtimex __argz_count __argz_next __argz_stringify __asprintf __backtrace
// __backtrace_symbols __backtrace_symbols_fd __bzero __clone __close __connect
// __dcgettext __dgettext __dn_comp __dn_expand __dn_skipname __dup2
// __endmntent __fcntl __ffs __fork __getauxval __getmntent_r __getpagesize
// __getpgid __getpid __gettimeofday __gmtime_r __iswctype __libc_calloc
// __libc_free __libc_mallinfo __libc_malloc __libc_mallopt __libc_memalign
// __libc_pvalloc __libc_realloc __libc_valloc __lseek __mbrlen __mbrtowc
// __mempcpy __nanosleep __open __pipe __poll __pthread_getspecific
// __pthread_key_create __pthread_mutex_destroy __pthread_mutex_init
// __pthread_mutex_lock __pthread_mutex_trylock __pthread_mutex_unlock
// __pthread_mutexattr_destroy __pthread_mutexattr_init
// __pthread_mutexattr_settype __pthread_once __pthread_rwlock_destroy
// __pthread_rwlock_init __pthread_rwlock_rdlock __pthread_rwlock_tryrdlock
// __pthread_rwlock_trywrlock __pthread_rwlock_unlock __pthread_rwlock_wrlock
// __pthread_setspecific __rawmemchr __read __res_init __res_mkquery
// __res_nmkquery __res_nquery __res_nquerydomain __res_nsearch __res_nsend
// __res_query __res_querydomain __res_send __sbrk __sched_get_priority_max
// __sched_get_priority_min __sched_getparam __sched_getscheduler
// __sched_setscheduler __sched_yield __select __send __setmntent __setpgid
// __sigaction __sigaddset __sigdelset __sigismember __sigsuspend __statfs
// __stpcpy __stpncpy __strcasecmp __strcasestr __strdup __strerror_r __strndup
// __strtok_r __strverscmp __sysconf __towctrans __vfork __vfscanf __vsnprintf
// __vsscanf __wait __waitpid __wcsncasecmp_l __write
#include "check.h"
#include <argz.h>
#include <stdarg.h>
#include <arpa/nameser.h>
#include <grp.h>
#include <limits.h>
#include <locale.h>
#include <malloc.h>
#include <mntent.h>
#include <netinet/in.h>
#include <poll.h>
#include <pthread.h>
#include <resolv.h>
#include <sched.h>
#include <signal.h>
#include <sys/auxv.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/statfs.h>
#include <sys/time.h>
#include <sys/timex.h>
#include <time.h>
#include <wchar.h>
#include <wctype.h>

// The name with its public twin's type.
#define A(n) ((__typeof__(&n))need("__" #n))
#define LIBC(n) ((__typeof__(&n))need("__libc_" #n))

static int once;
static void run_once(void) { once++; }
static int scan(const char *s, const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = A(vsscanf)(s, f, ap);
	va_end(ap);
	return r;
}
static int fscan(FILE *s, const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = A(vfscanf)(s, f, ap);
	va_end(ap);
	return r;
}
static int print(char *d, size_t n, const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = A(vsnprintf)(d, n, f, ap);
	va_end(ap);
	return r;
}
static int child(void *arg) { return *(int *)arg; }

static void memory(void) {
	char *p = LIBC(malloc)(8);
	CHECK(p);
	p = LIBC(realloc)(p, 100);
	CHECK(malloc_usable_size(p) >= 100);
	LIBC(free)(p);
	p = LIBC(calloc)(4, 4);
	CHECK(p && !memcmp(p, "\0\0\0\0", 4));
	free(p);
	p = LIBC(memalign)(256, 5);
	CHECK((uintptr_t)p % 256 == 0);
	free(p);
	size_t page = CALL(int (*)(void), __getpagesize)();
	p = LIBC(valloc)(5);
	CHECK(p && (uintptr_t)p % page == 0);
	free(p);
	p = LIBC(pvalloc)(5);
	CHECK(p && malloc_usable_size(p) >= page - 64);
	free(p);
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
	CALL(struct mallinfo (*)(void), __libc_mallinfo)();
	int r = LIBC(mallopt)(M_TRIM_THRESHOLD, 1 << 20);
	CHECK(r == 0 || r == 1);
	CHECK(CALL(void *(*)(intptr_t), __sbrk)(0) != (void *)-1);
}

static void strings(void) {
	char b[32] = "ab", *s, *save;
	size_t n;
	SAME(s = CALL(char *(*)(const char *), __strdup)("dup"), "dup");
	free(s);
	SAME(s = CALL(char *(*)(const char *, size_t), __strndup)("dup", 2), "du");
	free(s);
	CHECK(CALL(char *(*)(char *, const char *), __stpcpy)(b, "xyz") == b + 3);
	CHECK(CALL(char *(*)(char *, const char *, size_t), __stpncpy)(b, "pq", 5) == b + 2);
	CHECK(CALL(void *(*)(void *, const void *, size_t), __mempcpy)(b, "mem", 4) == b + 4);
	CHECK(CALL(void *(*)(const void *, int), __rawmemchr)(b, 'm') == b);
	CHECK(CALL(int (*)(const char *, const char *), __strcasecmp)("aB", "Ab") == 0);
	SAME(CALL(char *(*)(const char *, const char *), __strcasestr)("xxNeedle", "need"), "Needle");
	CHECK(CALL(int (*)(const char *, const char *), __strverscmp)("a9", "a10") < 0);
	strcpy(b, "a,b");
	SAME(CALL(char *(*)(char *, const char *, char **), __strtok_r)(b, ",", &save), "a");
	SAME(CALL(char *(*)(int, char *, size_t), __strerror_r)(ENOENT, b, sizeof b), "No such file or directory");
	CALL(void (*)(void *, size_t), __bzero)(b, 4);
	CHECK(b[0] == 0 && b[3] == 0);
	CHECK(CALL(int (*)(int), __ffs)(8) == 4);
	CHECK(CALL(size_t (*)(const char *, size_t), __argz_count)("a\0b", 4) == 2);
	SAME(CALL(char *(*)(const char *, size_t, const char *), __argz_next)("a\0b", 4, NULL), "a");
	memcpy(b, "a\0b", 4);
	CALL(void (*)(char *, size_t, int), __argz_stringify)(b, 4, '-');
	SAME(b, "a-b");
	CHECK(A(asprintf)(&s, "%d", 42) == 2);
	SAME(s, "42");
	free(s);
	CHECK(print(b, sizeof b, "%s", "v") == 1);
	CHECK(scan("17", "%zu", &n) == 1 && n == 17);
	SAME(CALL(char *(*)(const char *, const char *), __dgettext)("d", "msg"), "msg");
	SAME(CALL(char *(*)(const char *, const char *, int), __dcgettext)("d", "msg", LC_MESSAGES), "msg");
	wchar_t w;
	mbstate_t st = {0};
	CHECK(A(mbrtowc)(&w, "a", 1, &st) == 1 && w == L'a');
	CHECK(A(mbrlen)("a", 1, &st) == 1);
	CHECK(CALL(int (*)(wint_t, wctype_t), __iswctype)(L'a', wctype("alpha")));
	CHECK(CALL(wint_t (*)(wint_t, wctrans_t), __towctrans)(L'a', wctrans("toupper")) == L'A');
	locale_t c = newlocale(LC_ALL_MASK, "C", (locale_t)0);
	CHECK(A(wcsncasecmp_l)(L"aBx", L"AbY", 2, c) == 0);
}

static void files(void) {
	int fd[2], z = open("/dev/null", O_RDWR);
	char b[8];
	CHECK(CALL(int (*)(int *), __pipe)(fd) == 0);
	CHECK(A(write)(fd[1], "pipe", 4) == 4);
	struct pollfd p = {.fd = fd[0], .events = POLLIN};
	CHECK(A(poll)(&p, 1, 0) == 1);
	fd_set r;
	FD_ZERO(&r);
	FD_SET(fd[0], &r);
	struct timeval tv = {0};
	CHECK(A(select)(fd[0] + 1, &r, NULL, NULL, &tv) == 1);
	CHECK(A(read)(fd[0], b, 4) == 4 && !memcmp(b, "pipe", 4));
	CHECK(A(dup2)(z, fd[0]) == fd[0]);
	CHECK(A(fcntl)(fd[0], F_GETFD) == 0);
	CHECK(A(close)(fd[0]) == 0 && close(fd[0]) == -1);
	int f = CALL(int (*)(const char *, int, ...), __open)("/proc/self/exe", O_RDONLY);
	CHECK(A(lseek)(f, 1, SEEK_SET) == 1);
	CHECK(read(f, b, 3) == 3 && !memcmp(b, "ELF", 3));
	struct statfs s;
	CHECK(A(statfs)("/", &s) == 0 && s.f_bsize > 0);
	int sv[2];
	CHECK(socketpair(AF_UNIX, SOCK_STREAM, 0, sv) == 0);
	CHECK(A(send)(sv[0], "x", 1, 0) == 1 && read(sv[1], b, 1) == 1);
	struct sockaddr_in in = {.sin_family = AF_INET, .sin_port = htons(1), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	int so = socket(AF_INET, SOCK_STREAM, 0);
	CHECK(A(connect)(so, (void *)&in, sizeof in) == -1 && errno == ECONNREFUSED);
	FILE *m = CALL(FILE *(*)(const char *, const char *), __setmntent)("/proc/mounts", "r");
	struct mntent e;
	char big[4096];
	CHECK(m && CALL(struct mntent *(*)(FILE *, struct mntent *, char *, int), __getmntent_r)(m, &e, big, sizeof big));
	CHECK(CALL(int (*)(FILE *), __endmntent)(m) == 1);
	FILE *t = tmpfile();
	fputs("33", t);
	rewind(t);
	int v = 0;
	CHECK(fscan(t, "%d", &v) == 1 && v == 33);
	fclose(t);
}

static void processes(void) {
	CHECK(A(getpid)() == getpid());
	CHECK(A(getpgid)(0) == getpgid(0));
	CHECK(A(getauxval)(AT_PAGESZ) == (unsigned long)getpagesize());
	CHECK(CALL(long (*)(int), __sysconf)(_SC_PAGESIZE) == getpagesize());
	int st;
	pid_t p = A(fork)();
	if (!p) _exit(A(setpgid)(0, 0) ? 1 : 3);
	CHECK(A(waitpid)(p, &st, 0) == p && WEXITSTATUS(st) == 3);
	p = A(vfork)();
	if (!p) _exit(4);
	CHECK(A(wait)(&st) == p && WEXITSTATUS(st) == 4);
	int code = 5;
	char *stack = malloc(65536);
	p = A(clone)(child, stack + 65536, SIGCHLD, &code);
	CHECK(waitpid(p, &st, 0) == p && WEXITSTATUS(st) == 5);
	struct timespec ns = {0, 1000};
	CHECK(A(nanosleep)(&ns, NULL) == 0);
	struct timeval tv = {0};
	CHECK(CALL(int (*)(struct timeval *, void *), __gettimeofday)(&tv, NULL) == 0 && tv.tv_sec > 1700000000);
	struct tm tm;
	time_t zero = 0;
	CHECK(A(gmtime_r)(&zero, &tm) == &tm && tm.tm_year == 70);
	struct timex tx = {0};
	CHECK(CALL(int (*)(struct timex *), __adjtimex)(&tx) >= 0);
	CHECK(A(sched_get_priority_max)(SCHED_FIFO) == 99 && A(sched_get_priority_min)(SCHED_FIFO) == 1);
	CHECK(A(sched_yield)() == 0);
	struct sched_param sp = {.sched_priority = 7};
	CHECK(A(sched_getparam)(0, &sp) == 0 && sp.sched_priority == 0);
	int policy = A(sched_getscheduler)(0);
	CHECK(policy >= 0 && A(sched_setscheduler)(0, policy, &sp) == 0);
	sigset_t s;
	sigemptyset(&s);
	CHECK(CALL(int (*)(sigset_t *, int), __sigaddset)(&s, SIGUSR1) == 0);
	CHECK(CALL(int (*)(const sigset_t *, int), __sigismember)(&s, SIGUSR1) == 1);
	CHECK(CALL(int (*)(sigset_t *, int), __sigdelset)(&s, SIGUSR1) == 0 && !sigismember(&s, SIGUSR1));
	struct sigaction old;
	CHECK(A(sigaction)(SIGUSR1, NULL, &old) == 0 && old.sa_handler == SIG_DFL);
	st = CHILD({ alarm(1); A(sigsuspend)(&s); });
	CHECK(WIFSIGNALED(st) && WTERMSIG(st) == SIGALRM);
	void *at[4];
	int n = CALL(int (*)(void **, int), __backtrace)(at, 4);
	CHECK(n > 0);
	char **names = CALL(char **(*)(void *const *, int), __backtrace_symbols)(at, n);
	CHECK(names && names[0][0]);
	free(names);
	int z = open("/dev/null", O_WRONLY);
	CALL(void (*)(void *const *, int, int), __backtrace_symbols_fd)(at, n, z);
}

static void threads(void) {
	pthread_key_t k;
	CHECK(A(pthread_key_create)(&k, NULL) == 0);
	CHECK(A(pthread_setspecific)(k, &k) == 0 && A(pthread_getspecific)(k) == &k);
	pthread_mutexattr_t ma;
	pthread_mutex_t m;
	CHECK(A(pthread_mutexattr_init)(&ma) == 0 && A(pthread_mutexattr_settype)(&ma, PTHREAD_MUTEX_RECURSIVE) == 0);
	CHECK(A(pthread_mutex_init)(&m, &ma) == 0 && A(pthread_mutexattr_destroy)(&ma) == 0);
	CHECK(A(pthread_mutex_lock)(&m) == 0 && A(pthread_mutex_trylock)(&m) == 0);
	CHECK(A(pthread_mutex_unlock)(&m) == 0 && A(pthread_mutex_unlock)(&m) == 0);
	CHECK(A(pthread_mutex_destroy)(&m) == 0);
	pthread_rwlock_t w;
	CHECK(A(pthread_rwlock_init)(&w, NULL) == 0 && A(pthread_rwlock_rdlock)(&w) == 0);
	CHECK(A(pthread_rwlock_tryrdlock)(&w) == 0 && A(pthread_rwlock_trywrlock)(&w) == EBUSY);
	CHECK(A(pthread_rwlock_unlock)(&w) == 0 && A(pthread_rwlock_unlock)(&w) == 0);
	CHECK(A(pthread_rwlock_wrlock)(&w) == 0 && A(pthread_rwlock_unlock)(&w) == 0);
	CHECK(A(pthread_rwlock_destroy)(&w) == 0);
	static pthread_once_t o = PTHREAD_ONCE_INIT;
	A(pthread_once)(&o, run_once);
	A(pthread_once)(&o, run_once);
	CHECK(once == 1);
}

static void names(void) {
	unsigned char q[512], a[512];
	char d[256];
	// Internet class, address record. Nothing is sent.
	int n = ((int (*)(int, const char *, int, int, const unsigned char *, int, const unsigned char *, unsigned char *, int))need("__res_mkquery"))(ns_o_query, "a.example", ns_c_in, ns_t_a, NULL, 0, NULL, q, sizeof q);
	CHECK(n > 12);
	CHECK(((int (*)(const unsigned char *, const unsigned char *))need("__dn_skipname"))(q + 12, q + n) == 11);
	CHECK(((int (*)(const unsigned char *, const unsigned char *, const unsigned char *, char *, int))need("__dn_expand"))(q, q + n, q + 12, d, sizeof d) == 11);
	SAME(d, "a.example");
	CHECK(((int (*)(const char *, unsigned char *, int, unsigned char **, unsigned char **))need("__dn_comp"))("b.example", a, sizeof a, NULL, NULL) == 11);
	struct __res_state st;
	memset(&st, 0, sizeof st);
	CHECK(((int (*)(void))need("__res_init"))() == 0);
	CHECK(res_ninit(&st) == 0);
	CHECK(((int (*)(res_state, int, const char *, int, int, const unsigned char *, int, const unsigned char *, unsigned char *, int))need("__res_nmkquery"))(&st, ns_o_query, "a.example", ns_c_in, ns_t_a, NULL, 0, NULL, q, sizeof q) == n);
	// These need a name server; without one they must fail, not crash.
	st.nscount = 1;
	st.retry = 1;
	st.retrans = 1;
	st.nsaddr_list[0] = (struct sockaddr_in){.sin_family = AF_INET, .sin_port = htons(9), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	CHECK(CALL(int (*)(res_state, const char *, int, int, unsigned char *, int), __res_nquery)(&st, "a.example", 1, 1, a, sizeof a) == -1);
	CHECK(CALL(int (*)(res_state, const char *, const char *, int, int, unsigned char *, int), __res_nquerydomain)(&st, "a", "example", 1, 1, a, sizeof a) == -1);
	CHECK(CALL(int (*)(res_state, const char *, int, int, unsigned char *, int), __res_nsearch)(&st, "a.example", 1, 1, a, sizeof a) == -1);
	CHECK(CALL(int (*)(res_state, const unsigned char *, int, unsigned char *, int), __res_nsend)(&st, q, n, a, sizeof a) == -1);
	need("__res_query");
	need("__res_querydomain");
	need("__res_send");
	res_nclose(&st);
}

int main(void) {
	memory();
	strings();
	files();
	processes();
	threads();
	names();
	DONE();
}

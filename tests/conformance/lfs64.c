// cflags: -D_LARGEFILE64_SOURCE
// The *64 names from 32-bit times. On 64-bit systems they equal the plain ones.
#include "check.h"
#include <aio.h>
#include <dirent.h>
#include <fts.h>
#include <ftw.h>
#include <glob.h>
#include <limits.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/sendfile.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/statvfs.h>
#include <sys/uio.h>

static int visits, saw_dir;
static int visit(const char *p, const struct stat64 *s, int t) {
	visits++;
	saw_dir |= t == FTW_D;
	return 0;
}
static int nvisit(const char *p, const struct stat64 *s, int t, struct FTW *f) {
	visits++;
	saw_dir |= t == FTW_D && f->level == 0;
	return 0;
}
static int not_dot(const struct dirent64 *d) { return d->d_name[0] != '.'; }

int main(void) {
	char dir[] = "/tmp/lfsXXXXXX", b[4096];
	CHECK(mkdtemp(dir) && chdir(dir) == 0);
	int f = open64("a", O_RDWR | O_CREAT, 0600);
	CHECK(f >= 0 && close(creat64("b", 0600)) == 0);
	CHECK(pwrite64(f, "0123456789", 10, 0) == 10);
	CHECK(pread64(f, b, 2, 3) == 2 && !memcmp(b, "34", 2));
	CHECK(((typeof(&pread64))need("__pread64"))(f, b, 1, 9) == 1 && b[0] == '9');
	CHECK(((typeof(&pwrite64))need("__pwrite64"))(f, "x", 1, 9) == 1);
	int g = ((int (*)(const char *, int, ...))need("__open64"))("a", O_RDONLY);
	CHECK(g >= 0 && lseek64(g, 9, SEEK_SET) == 9 && read(g, b, 1) == 1 && b[0] == 'x');
	close(g);
	g = CALL(int (*)(const char *, int), __open64_2)("a", O_RDONLY);
	CHECK(g >= 0 && close(g) == 0);
	g = CALL(int (*)(int, const char *, int), __openat64_2)(AT_FDCWD, "a", O_RDONLY);
	CHECK(g >= 0 && close(g) == 0);
	g = openat64(AT_FDCWD, "a", O_RDONLY);
	CHECK(fcntl64(g, F_GETFL) == O_RDONLY || (fcntl64(g, F_GETFL) & O_ACCMODE) == O_RDONLY);
	struct iovec v = {b, 2};
	CHECK(preadv64(g, &v, 1, 1) == 2 && !memcmp(b, "12", 2));
	CHECK(preadv64v2(g, &v, 1, 2, 0) == 2 && !memcmp(b, "23", 2));
	CHECK(pwritev64(f, &v, 1, 0) == 2 && pwritev64v2(f, &v, 1, 4, 0) == 2);
	off64_t at = 0;
	int out = creat64("c", 0600);
	CHECK(sendfile64(out, g, &at, 5) == 5 && at == 5);
	CHECK(posix_fadvise64(g, 0, 0, POSIX_FADV_NORMAL) == 0);
	CHECK(ftruncate64(f, 100) == 0 && truncate64("a", 50) == 0);
	CHECK(posix_fallocate64(f, 0, 60) == 0);
	CHECK(fallocate64(f, 0, 0, 70) == 0 || errno == EOPNOTSUPP);
	struct stat64 s;
	CHECK(stat64("a", &s) == 0 && s.st_size >= 60);
	CHECK(lstat64("a", &s) == 0 && fstat64(f, &s) == 0 && fstatat64(AT_FDCWD, "a", &s, 0) == 0);
#ifdef __x86_64__
	int ver = 1;
#else
	int ver = 0;
#endif
	s.st_size = 0;
	CHECK(CALL(int (*)(int, const char *, struct stat64 *), __xstat64)(ver, "a", &s) == 0 && s.st_size >= 60);
	CHECK(CALL(int (*)(int, const char *, struct stat64 *), __lxstat64)(ver, "a", &s) == 0);
	CHECK(CALL(int (*)(int, int, struct stat64 *), __fxstat64)(ver, f, &s) == 0);
	CHECK(CALL(int (*)(int, int, const char *, struct stat64 *, int), __fxstatat64)(ver, AT_FDCWD, "a", &s, 0) == 0);
	struct statfs64 fs;
	CHECK(statfs64(".", &fs) == 0 && fstatfs64(f, &fs) == 0 && fs.f_bsize > 0);
	struct statvfs64 vfs;
	CHECK(statvfs64(".", &vfs) == 0 && fstatvfs64(f, &vfs) == 0 && vfs.f_bsize > 0);
	char *m = mmap64(NULL, 10, PROT_READ, MAP_SHARED, f, 0);
	CHECK(m != MAP_FAILED && m[3] == '3');

	FILE *h = fopen64("a", "r+");
	fpos64_t pos;
	CHECK(fseeko64(h, 3, SEEK_SET) == 0 && ftello64(h) == 3 && fgetpos64(h, &pos) == 0);
	CHECK(getc(h) == '3' && fsetpos64(h, &pos) == 0 && getc(h) == '3');
	h = freopen64("b", "r", h);
	CHECK(h && getc(h) == EOF);
	fclose(h);
	h = tmpfile64();
	CHECK(h && fputs("t", h) >= 0);
	fclose(h);
	char t1[] = "XXXXXX", t2[] = "XXXXXX", t3[] = "XXXXXX.x", t4[] = "XXXXXX.x";
	CHECK(mkstemp64(t1) >= 0 && mkostemp64(t2, O_CLOEXEC) >= 0 && mkstemps64(t3, 2) >= 0 && mkostemps64(t4, 2, 0) >= 0);
	unlink(t1), unlink(t2), unlink(t3), unlink(t4);

	struct dirent64 **list, *e, one, *res;
	int n = scandir64(".", &list, not_dot, alphasort64);
	CHECK(n == 3 && !strcmp(list[0]->d_name, "a") && !strcmp(list[2]->d_name, "c"));
	CHECK(versionsort64((const struct dirent64 **)&list[0], (const struct dirent64 **)&list[1]) < 0);
	DIR *d = opendir(".");
	CHECK((e = readdir64(d)) && e->d_name[0]);
	CHECK(readdir64_r(d, &one, &res) == 0 && res == &one);
	int dfd = open(".", O_RDONLY | O_DIRECTORY);
	CHECK(CALL(ssize_t (*)(int, void *, size_t), getdents64)(dfd, b, sizeof b) > 0);
	lseek(dfd, 0, SEEK_SET);
	off64_t base;
	CHECK(getdirentries64(dfd, b, sizeof b, &base) > 0);
	glob64_t gl;
	CHECK(glob64("[ab]", 0, NULL, &gl) == 0 && gl.gl_pathc == 2);
	globfree64(&gl);
	CHECK(ftw64(".", visit, 8) == 0 && visits == 4 && saw_dir);
	visits = saw_dir = 0;
	CHECK(nftw64(".", nvisit, 8, FTW_PHYS) == 0 && visits == 4 && saw_dir);
	char *roots[] = {".", NULL};
	FTS64 *w = fts64_open(roots, FTS_PHYSICAL | FTS_NOCHDIR, NULL);
	FTSENT64 *x = fts64_read(w);
	CHECK(x && x->fts_info == FTS_D && fts64_children(w, 0));
	CHECK(fts64_set(w, x, FTS_SKIP) == 0 && (x = fts64_read(w)) && x->fts_info == FTS_DP);
	CHECK(fts64_close(w) == 0);

	struct rlimit64 r;
	CHECK(getrlimit64(RLIMIT_NOFILE, &r) == 0 && setrlimit64(RLIMIT_NOFILE, &r) == 0);
	CHECK(prlimit64(0, RLIMIT_NOFILE, NULL, &r) == 0 && r.rlim_cur > 0);

	struct aiocb64 c = {.aio_fildes = f, .aio_buf = "AIO", .aio_nbytes = 3};
	const struct aiocb64 *wait[] = {&c};
	CHECK(aio_write64(&c) == 0);
	while (aio_error64(&c) == EINPROGRESS) aio_suspend64(wait, 1, NULL);
	CHECK(aio_error64(&c) == 0 && aio_return64(&c) == 3);
	c.aio_buf = b;
	CHECK(aio_read64(&c) == 0 && aio_suspend64(wait, 1, NULL) == 0 && aio_return64(&c) == 3 && !memcmp(b, "AIO", 3));
	CHECK(aio_fsync64(O_SYNC, &c) == 0 && aio_suspend64(wait, 1, NULL) == 0);
	CHECK(aio_cancel64(f, NULL) == AIO_ALLDONE);
	struct aiocb64 *jobs[] = {&c};
	c.aio_lio_opcode = LIO_READ;
	CHECK(lio_listio64(LIO_WAIT, jobs, 1, NULL) == 0 && aio_return64(&c) == 3);
	unlink("a"), unlink("b"), unlink("c"), chdir("/"), rmdir(dir);
	DONE();
}

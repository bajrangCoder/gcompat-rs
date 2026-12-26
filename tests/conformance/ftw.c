#include "check.h"
#include <ftw.h>
#include <sys/stat.h>
static char seen[256];
static int order(const char *p, const struct stat *s, int type, struct FTW *f) {
	char b[64];
	snprintf(b, sizeof b, "%s:%d:%d ", p + f->base, type, f->level);
	strcat(seen, b);
	return 0;
}
static int stop(const char *p, const struct stat *s, int type) { return type == FTW_F ? 7 : 0; }
int main(void) {
	char d[] = "/tmp/ftwXXXXXX", cmd[64];
	mkdtemp(d);
	chdir(d);
	mkdir("r", 0700), mkdir("r/d", 0700);
	symlink("nowhere", "r/d/l");
	CHECK(nftw("r", order, 8, FTW_PHYS) == 0);
	SAME(seen, "r:1:0 d:1:1 l:4:2 ");  // FTW_D is 1, FTW_SL 4
	seen[0] = 0;
	CHECK(nftw("r", order, 8, FTW_DEPTH) == 0);
	SAME(seen, "l:6:2 d:5:1 r:5:0 ");  // FTW_SLN is 6, FTW_DP 5
	close(creat("r/f", 0600));
	CHECK(ftw("r", stop, 8) == 7);
	CHECK(ftw("missing", stop, 8) == -1 && errno == ENOENT);
	sprintf(cmd, "rm -r %s", d);
	system(cmd);
	DONE();
}

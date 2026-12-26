#include "check.h"
#include <fts.h>
#include <sys/stat.h>
static int by_name(const FTSENT **a, const FTSENT **b) { return strcmp((*a)->fts_name, (*b)->fts_name); }
static char seen[512];
static void walk(char *root, int options) {
	char *roots[] = {root, NULL};
	FTS *t = fts_open(roots, options, by_name);
	FTSENT *e;
	seen[0] = 0;
	CHECK(t != NULL);
	while ((e = fts_read(t))) {
		if (e->fts_info == FTS_D && !strcmp(e->fts_name, "skip")) fts_set(t, e, FTS_SKIP);
		char b[64];
		snprintf(b, sizeof b, "%s%s:%d", seen[0] ? " " : "", e->fts_path + (e->fts_level ? strlen(root) + 1 : strlen(root)), e->fts_info);
		strcat(seen, b);
		CHECK(e->fts_pathlen == strlen(e->fts_path) && e->fts_namelen == strlen(e->fts_name));
	}
	CHECK(errno == 0 && fts_close(t) == 0);
}
int main(void) {
	char d[] = "/tmp/ftsXXXXXX";
	mkdtemp(d);
	chdir(d);
	mkdir("dir", 0700), mkdir("dir/sub", 0700), mkdir("skip", 0700), mkdir("empty", 0700);
	close(creat("dir/file", 0600)), close(creat("skip/x", 0600)), close(creat("z", 0600));
	symlink("dir", "link"), symlink("nowhere", "broken"), symlink("..", "dir/sub/up");
	// The numbers are FTS_D 1, FTS_DC 2, FTS_DP 6, FTS_F 8, FTS_SL 12, FTS_SLNONE 13.
	walk(d, FTS_PHYSICAL | FTS_NOCHDIR);
	SAME(seen, ":1 broken:12 dir:1 dir/file:8 dir/sub:1 dir/sub/up:12 dir/sub:6 dir:6 empty:1 empty:6 link:12 skip:1 skip:6 z:8 :6");
	walk(d, FTS_LOGICAL | FTS_NOCHDIR);
	SAME(seen, ":1 broken:13 dir:1 dir/file:8 dir/sub:1 dir/sub/up:2 dir/sub:6 dir:6 empty:1 empty:6 link:1 link/file:8 link/sub:1 link/sub/up:2 link/sub:6 link:6 skip:1 skip:6 z:8 :6");
	char *roots[] = {"dir", "z", NULL};
	FTS *t = fts_open(roots, FTS_PHYSICAL | FTS_NOCHDIR, by_name);
	FTSENT *e = fts_children(t, 0);
	CHECK(e && !strcmp(e->fts_name, "dir") && e->fts_link && !strcmp(e->fts_link->fts_name, "z") && !e->fts_link->fts_link);
	e = fts_read(t);
	SAME(e->fts_name, "dir");
	FTSENT *c = fts_children(t, 0);
	CHECK(c && !strcmp(c->fts_name, "file") && c->fts_statp->st_size == 0 && c->fts_level == 1 && c->fts_parent == e);
	e = fts_read(t);
	SAME(e->fts_path, "dir/file");
	CHECK(fts_close(t) == 0);
	CHECK(fts_open(roots, FTS_PHYSICAL | 0x1000, NULL) == NULL && errno == EINVAL);
	char *none[] = {"missing", NULL};
	t = fts_open(none, FTS_PHYSICAL, NULL);
	e = fts_read(t);
	CHECK(e && e->fts_info == FTS_NS && e->fts_errno == ENOENT);
	fts_close(t);
	char cmd[64];
	sprintf(cmd, "rm -r %s", d);
	system(cmd);
	DONE();
}

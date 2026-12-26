#include "check.h"
#include <glob.h>
#include <sys/stat.h>
static char *list(const char *p, int flags) {
	static char out[256];
	glob_t g;
	int r = glob(p, flags, NULL, &g);
	if (r) return sprintf(out, "error %d", r), out;
	out[0] = 0;
	for (size_t i = 0; i < g.gl_pathc; i++) sprintf(out + strlen(out), "%s%s", i ? " " : "", g.gl_pathv[i]);
	if (flags & GLOB_BRACE && (g.gl_flags & GLOB_MAGCHAR) != 0) strcat(out, " magic");
	globfree(&g);
	return out;
}
int main(void) {
	char d[] = "/tmp/globXXXXXX", cmd[64];
	mkdtemp(d);
	chdir(d);
	close(creat("a.c", 0600)), close(creat("b.h", 0600)), close(creat("c.txt", 0600)), mkdir("dir", 0700);
	SAME(list("*.{c,h}", GLOB_BRACE), "a.c b.h magic");
	SAME(list("{b.h,a.c}", GLOB_BRACE), "b.h a.c");
	SAME(list("{a,b,{c.t,x}}*", GLOB_BRACE), "a.c b.h c.txt magic");
	SAME(list("*.{q,z}", GLOB_BRACE), "error 3");
	SAME(list("*.{q,z}", GLOB_BRACE | GLOB_NOCHECK), "*.{q,z} magic");
	SAME(list("plain", GLOB_NOMAGIC), "plain");
	SAME(list("no*pe", GLOB_NOMAGIC), "error 3");
	SAME(list("*.c", 0), "a.c");
	SAME(list("d*", GLOB_ONLYDIR), "dir");
	CHECK(glob_pattern_p("a*", 1) == 1 && glob_pattern_p("a\\*", 1) == 0 && glob_pattern_p("a\\*", 0) == 1);
	CHECK(glob_pattern_p("a[b", 1) == 0 && glob_pattern_p("a[b]", 1) == 1 && glob_pattern_p("ab", 1) == 0);
	sprintf(cmd, "rm -r %s", d);
	system(cmd);
	DONE();
}

// Files in /etc that musl has no functions for. Writes them, so it needs root.
#include "check.h"
#include <aliases.h>
#include <arpa/inet.h>
#include <fstab.h>
#include <gshadow.h>
#include <netdb.h>
#include <rpc/netdb.h>
#include <shadow.h>
#include <sys/socket.h>
#include <unistd.h>
// Other tests need /etc/hosts as it was, so every file is put back at the end.
static struct { const char *path; char text[65536]; long size; } old[16];
static void restore(void) {
	for (int i = 0; old[i].path; i++) {
		if (old[i].size < 0) {
			unlink(old[i].path);
			continue;
		}
		FILE *f = fopen(old[i].path, "w");
		fwrite(old[i].text, 1, old[i].size, f);
		fclose(f);
	}
}
static void put(const char *path, const char *text) {
	int i = 0;
	while (old[i].path && strcmp(old[i].path, path)) i++;
	if (!old[i].path) {
		FILE *f = fopen(path, "r");
		old[i].size = f ? (long)fread(old[i].text, 1, sizeof old[i].text, f) : -1;
		if (f) fclose(f);
		if (i == 0) atexit(restore);
		old[i].path = path;
	}
	FILE *f = fopen(path, "w");
	if (!f) SKIP("needs a writable /etc");
	fputs(text, f);
	fclose(f);
}
#define IS(a, b) (!strcmp(a, b))
int main(void) {
	char b[1024];
	int e = 0;
	if (geteuid()) SKIP("needs root");
	// Debian asks NIS for netgroups.
	put("/etc/nsswitch.conf", "netgroup: files\nnetworks: files\nservices: files\nshadow: files\n");
	put("/etc/aliases", "# comment\npostmaster: root\nTeam: ann, bob,\n  carl\n\nlast: \"x y\"\ninc: :include:/tmp/gcrs-inc, tail\n");
	put("/tmp/gcrs-inc", "i1, i2\ni3\n");
	struct aliasent al, *a;
	setaliasent();
	a = getaliasent();
	CHECK(a && IS(a->alias_name, "postmaster") && a->alias_members_len == 1 && IS(a->alias_members[0], "root") && a->alias_local == 1);
	CHECK(getaliasent_r(&al, b, sizeof b, &a) == 0 && a == &al && IS(a->alias_name, "Team") && a->alias_members_len == 3 && IS(a->alias_members[1], "bob") && IS(a->alias_members[2], "carl"));
	endaliasent();
	a = getaliasbyname("team");
	CHECK(a && a->alias_members_len == 3 && !getaliasbyname("nobody-here"));
	CHECK(getaliasbyname_r("team", &al, b, sizeof b, &a) == 0 && a == &al && getaliasbyname_r("team", &al, b, 8, &a) == ERANGE && !a);
	CHECK(getaliasbyname_r("nobody-here", &al, b, sizeof b, &a) == 0 && !a);

	a = getaliasbyname("inc");
	CHECK(a && a->alias_members_len == 4 && IS(a->alias_members[2], "i3") && IS(a->alias_members[3], "tail"));

	put("/etc/gshadow", "wheel:!:ann:bob,carl\nempty:*::\n");
	struct sgrp sg, *g = getsgnam("wheel");
	CHECK(g && IS(g->sg_namp, "wheel") && IS(g->sg_passwd, "!") && IS(g->sg_adm[0], "ann") && !g->sg_adm[1] && IS(g->sg_mem[1], "carl") && !g->sg_mem[2]);
	setsgent();
	CHECK((g = getsgent()) && IS(g->sg_namp, "wheel") && getsgent_r(&sg, b, sizeof b, &g) == 0 && g == &sg && IS(sg.sg_namp, "empty") && !sg.sg_mem[0]);
	CHECK(getsgent_r(&sg, b, sizeof b, &g) == ENOENT && !g);
	endsgent();
	CHECK(getsgnam_r("empty", &sg, b, sizeof b, &g) == 0 && g == &sg && getsgnam_r("wheel", &sg, b, 6, &g) == ERANGE && getsgnam_r("none", &sg, b, sizeof b, &g) == 0 && !g);
	g = sgetsgent("a:b:c,d:e");
	CHECK(g && IS(g->sg_adm[1], "d") && IS(g->sg_mem[0], "e") && sgetsgent_r("x:y::z", &sg, b, sizeof b, &g) == 0 && IS(g->sg_mem[0], "z"));
	FILE *f = fopen("/etc/gshadow", "r+");
	CHECK((g = fgetsgent(f)) && IS(g->sg_namp, "wheel") && fgetsgent_r(f, &sg, b, sizeof b, &g) == 0 && IS(g->sg_namp, "empty"));
	fclose(f);
	f = open_memstream(&(char *){0}, &(size_t){0});
	char *text;
	size_t size;
	f = open_memstream(&text, &size);
	char *adm[] = {"a", "b", 0}, *mem[] = {"c", 0};
	CHECK(putsgent(&(struct sgrp){"n", NULL, adm, mem}, f) == 0);
	fclose(f);
	CHECK(IS(text, "n::a,b:c\n"));

	struct spwd sp, *s = sgetspent("me:$6$x:19000:0:99999:7:::");
	CHECK(s && IS(s->sp_namp, "me") && IS(s->sp_pwdp, "$6$x") && s->sp_lstchg == 19000 && s->sp_max == 99999 && s->sp_warn == 7 && s->sp_inact == -1);
	CHECK(sgetspent_r("me:x:1:2:3:4:5:6:", &sp, b, sizeof b, &s) == 0 && s == &sp && sp.sp_expire == 6 && sgetspent_r("me:x:1:2:3:4:5:6:", &sp, b, 2, &s) == ERANGE);

	put("/etc/shadow", "root:*:19000:0:99999:7:::\nbroken\nme:x:::::::\n");
	setspent();
	CHECK((s = getspent()) && IS(s->sp_namp, "root") && s->sp_max == 99999 && (s = getspent()) && IS(s->sp_namp, "me") && s->sp_min == -1 && !getspent());
	endspent();
	put("/etc/services", "# c\nssh 22/tcp # x\ndomain 53/udp nameserver dns\n");
	setservent(0);
	struct servent *sv = getservent();
	CHECK(sv && IS(sv->s_name, "ssh") && ntohs(sv->s_port) == 22 && IS(sv->s_proto, "tcp") && !sv->s_aliases[0] && (sv = getservent()) && IS(sv->s_aliases[1], "dns") && !getservent());
	endservent();
	CHECK(sgetspent("a:b:1:2") == NULL && sgetspent_r("a:b:x:::::", &sp, b, sizeof b, &s) == 0 && !s);
	errno = 0;
	CHECK(putsgent(&(struct sgrp){"a:b", "p", (char *[]){0}, (char *[]){0}}, stdout) == -1 && errno == EINVAL);

	put("/etc/rpc", "portmapper 100000 portmap sunrpc # x\nnfs 100003 nfsprog\n");
	struct rpcent rp, *r = getrpcbyname("sunrpc");
	CHECK(r && r->r_number == 100000 && IS(r->r_name, "portmapper") && IS(r->r_aliases[0], "portmap"));
	CHECK((r = getrpcbynumber(100003)) && IS(r->r_name, "nfs") && !getrpcbynumber(5));
	setrpcent(0);
	CHECK((r = getrpcent()) && r->r_number == 100000 && getrpcent_r(&rp, b, sizeof b, &r) == 0 && r->r_number == 100003 && getrpcent_r(&rp, b, sizeof b, &r) == ENOENT);
	endrpcent();
	CHECK(getrpcbyname_r("nfsprog", &rp, b, sizeof b, &r) == 0 && r == &rp && getrpcbynumber_r(100000, &rp, b, sizeof b, &r) == 0 && r == &rp && getrpcbynumber_r(5, &rp, b, sizeof b, &r) == 0 && !r);

	put("/etc/hosts", "127.0.0.1 localhost\n::1 six\nfe00::0 only6\n10.1.2.3 far away\n");
	put("/etc/networks", "default 0.0.0.0\nloopback 127.0.0.0 lo\nlink 169.254\n");
	struct netent ne, *n = getnetbyname("lo");
	CHECK(n && IS(n->n_name, "loopback") && n->n_net == 0x7f000000 && n->n_addrtype == AF_INET && IS(n->n_aliases[0], "lo"));
	n = getnetbyname("link");
	CHECK(n && n->n_net == 0xa9fe0000);
	CHECK((n = getnetbyaddr(0x7f000000, AF_INET)) && IS(n->n_name, "loopback"));
	setnetent(0);
	CHECK((n = getnetent()) && IS(n->n_name, "default") && getnetent_r(&ne, b, sizeof b, &n, &e) == 0 && IS(ne.n_name, "loopback"));
	endnetent();
	CHECK(getnetbyname_r("loopback", &ne, b, sizeof b, &n, &e) == 0 && n == &ne && getnetbyaddr_r(0x7f000000, AF_INET, &ne, b, sizeof b, &n, &e) == 0 && n == &ne);
	CHECK(getnetbyname_r("nowhere", &ne, b, sizeof b, &n, &e) == 0 && !n && e == HOST_NOT_FOUND);

	struct hostent he, *h;
	sethostent(0);
	CHECK(gethostent_r(&he, b, sizeof b, &h, &e) == 0 && h == &he && he.h_length == (he.h_addrtype == AF_INET ? 4 : 16) && he.h_name[0]);
	sethostent(0);
	// IPv4 only, and ::1 as 127.0.0.1.
	CHECK((h = gethostent()) && IS(h->h_name, "localhost") && (h = gethostent()) && IS(h->h_name, "six") && h->h_length == 4 && h->h_addr_list[0][0] == 127 && (h = gethostent()) && IS(h->h_aliases[0], "away") && !gethostent());
	CHECK(gethostent_r(&he, b, sizeof b, &h, &e) == ENOENT && !h);
	endhostent();

	put("/etc/netgroup", "team (host1,ann,dom) (host2,,) other\nother (-,bob,)\nloop loop (h,u,d)\n");
	char *x, *y, *z;
	CHECK(setnetgrent("team") == 1 && getnetgrent(&x, &y, &z) == 1 && IS(x, "host1") && IS(y, "ann") && IS(z, "dom"));
	CHECK(getnetgrent_r(&x, &y, &z, b, sizeof b) == 1 && IS(x, "host2") && !y && !z && getnetgrent(&x, &y, &z) == 1 && IS(x, "-") && IS(y, "bob") && getnetgrent(&x, &y, &z) == 0);
	endnetgrent();
	CHECK(innetgr("team", "host1", "ann", "dom") == 1 && innetgr("team", "host1", "bob", NULL) == 0 && innetgr("team", NULL, "bob", NULL) == 1 && innetgr("team", "host2", "anyone", "any") == 1);
	CHECK(innetgr("team", "HOST1", "ann", "DOM") == 1 && innetgr("team", NULL, "ANN", NULL) == 1 && innetgr("other", NULL, "BOB", NULL) == 0 && innetgr("loop", "h", NULL, NULL) == 1 && innetgr("loop", "q", NULL, NULL) == 0 && innetgr("none", NULL, NULL, NULL) == 0);

	put("/etc/fstab", "# c\n/dev/a\\040x / ext4 ro,noatime 1 2\n/dev/b none swap sw 0 0\n/dev/c /m ext4 defaults 0 0\n");
	struct fstab *fs;
	CHECK(setfsent() == 1 && (fs = getfsent()) && IS(fs->fs_spec, "/dev/a x") && IS(fs->fs_file, "/") && IS(fs->fs_vfstype, "ext4") && IS(fs->fs_mntops, "ro,noatime") && IS(fs->fs_type, "ro") && fs->fs_freq == 1 && fs->fs_passno == 2);
	CHECK((fs = getfsspec("/dev/b")) && IS(fs->fs_type, "sw") && (fs = getfsfile("/m")) && IS(fs->fs_spec, "/dev/c") && IS(fs->fs_type, "??") && !getfsfile("/nope"));
	endfsent();
	DONE();
}

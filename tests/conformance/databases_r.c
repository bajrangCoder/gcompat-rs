#include "check.h"
#include <grp.h>
#include <netdb.h>
#include <pwd.h>
#include <shadow.h>
#include <utmp.h>
static FILE *text(char *s) { return fmemopen(s, strlen(s), "r"); }
int main(void) {
	char b[1024], tiny[4];
	struct passwd p, *pr;
	setpwent();
	CHECK(getpwent_r(&p, b, sizeof b, &pr) == 0 && pr == &p && !strcmp(p.pw_name, "root") && p.pw_dir[0] == '/');
	setpwent();
	CHECK(getpwent_r(&p, tiny, sizeof tiny, &pr) == ERANGE && pr == NULL);
	CHECK(getpwent_r(&p, b, sizeof b, &pr) == 0 && !strcmp(p.pw_name, "root"));
	while (getpwent_r(&p, b, sizeof b, &pr) == 0) {}
	CHECK(pr == NULL && getpwent_r(&p, b, sizeof b, &pr) == ENOENT);
	endpwent();
	FILE *f = text("me:x:5:6:Me:/me:/bin/sh\n");
	CHECK(fgetpwent_r(f, &p, b, sizeof b, &pr) == 0 && p.pw_uid == 5 && p.pw_gid == 6 && !strcmp(p.pw_shell, "/bin/sh"));
	CHECK(fgetpwent_r(f, &p, b, sizeof b, &pr) == ENOENT && pr == NULL);
	struct group g, *gr;
	setgrent();
	CHECK(getgrent_r(&g, b, sizeof b, &gr) == 0 && gr == &g && !strcmp(g.gr_name, "root"));
	endgrent();
	CHECK(fgetgrent_r(text("team:x:7:ann,bob\n"), &g, b, sizeof b, &gr) == 0 && g.gr_gid == 7);
	CHECK(!strcmp(g.gr_mem[0], "ann") && !strcmp(g.gr_mem[1], "bob") && g.gr_mem[2] == NULL);
	struct spwd s, *sr;
	setspent();
	CHECK(getspent_r(&s, b, sizeof b, &sr) == 0 && !strcmp(s.sp_namp, "root"));
	endspent();
	CHECK(fgetspent_r(text("me:!:1:2:3:4:::\n"), &s, b, sizeof b, &sr) == 0 && s.sp_min == 2 && !strcmp(s.sp_pwdp, "!"));
	// Debian's image has no /etc/protocols; then only the calls are checked.
	struct protoent q, *qr;
	int r = getprotobyname_r("tcp", &q, b, sizeof b, &qr);
	CHECK(r == 0 || r == ENOENT);
	CHECK(qr == NULL || q.p_proto == 6);
	r = getprotobynumber_r(17, &q, b, sizeof b, &qr);
	CHECK(qr == NULL || !strcmp(q.p_name, "udp"));
	setprotoent(0);
	r = getprotoent_r(&q, b, sizeof b, &qr);
	CHECK(r == 0 ? qr == &q && q.p_name[0] : r == ENOENT);
	struct servent v, *vr;
	setservent(0);
	r = getservent_r(&v, b, sizeof b, &vr);
	CHECK(r == 0 ? vr == &v && v.s_port && v.s_proto[0] : r == ENOENT && vr == NULL);
	struct utmp u, *ur, want = {.ut_type = USER_PROCESS, .ut_id = "zz", .ut_line = "none"};
	setutent();
	r = getutent_r(&u, &ur);
	CHECK(r == 0 ? ur == &u : ur == NULL);
	CHECK(getutid_r(&want, &u, &ur) == -1 && getutline_r(&want, &u, &ur) == -1);
	DONE();
}

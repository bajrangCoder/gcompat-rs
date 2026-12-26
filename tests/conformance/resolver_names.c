// cflags: -Wl,--no-as-needed -lresolv
// Names, times and records of <arpa/nameser.h> and <resolv.h> as text.
#include "check.h"
#include <arpa/nameser.h>
#include <netinet/in.h>
#include <resolv.h>
#define IS(a, b) (!strcmp(a, b))
static u_char msg[600] = {0, 1, 0x81, 0x80, 0, 1, 0, 9, 0, 0, 0, 0, 1, 'x', 2, 'e', 'x', 0, 0, 1, 0, 1};
static int at = 22;
static void add(int type, int ttl, const char *data, int n) {
	u_char h[] = {0xc0, 12, type >> 8, type, 0, 1, 0, 0, ttl >> 8, ttl, 0, n};
	memcpy(msg + at, h, 12);
	memcpy(msg + at + 12, data, n);
	at += 12 + n;
}
#define ADD(type, ttl, data) add(type, ttl, data, sizeof data - 1)
int main(void) {
	u_char w[256], l[256], m[512] = {0};
	char b[1000];
	CHECK(ns_name_pton("a.B\\.c\\010.example.com.", w, 256) == 1 && w[0] == 1 && w[2] == 4 && w[4] == '.' && w[6] == 10);
	CHECK(ns_name_ntop(w, b, 256) == 23 && IS(b, "a.B\\.c\\010.example.com"));
	CHECK(ns_name_pton("x", w, 256) == 0 && ns_name_pton("", w, 256) == 0 && ns_name_pton(".", w, 256) == 1 && w[0] == 0 && ns_name_ntop(w, b, 256) == 2 && IS(b, "."));
	errno = 0;
	CHECK(ns_name_pton("a..b", w, 256) == -1 && errno == EMSGSIZE && ns_name_pton("abc", w, 3) == -1 && ns_name_pton("abcdefghijabcdefghijabcdefghijabcdefghijabcdefghijabcdefghijabcd", w, 256) == -1);
	CHECK(ns_name_pton("ABC.Def", w, 256) == 0 && ns_name_ntol(w, l, 256) == 9 && ns_name_ntop(l, b, 256) == 8 && IS(b, "abc.def"));
	const u_char *dp[20] = {m, 0}, **end = dp + 20, *p;
	CHECK(ns_name_compress("www.example.com", m + 12, 500, dp, end) == 17 && dp[1] == m + 12);
	CHECK(ns_name_compress("ftp.Example.com", m + 29, 480, dp, end) == 6 && m[33] == 0xc0 && m[34] == 16 && dp[2] == m + 29);
	CHECK(ns_name_unpack(m, m + 512, m + 29, w, 256) == 6 && ns_name_ntop(w, b, 256) == 16 && IS(b, "ftp.example.com"));
	p = m + 29;
	CHECK(ns_name_skip(&p, m + 512) == 0 && p == m + 35);
	ns_name_rollback(m + 29, dp, end);
	CHECK(dp[1] == m + 12 && !dp[2]);
	ns_name_pton("mail.example.com", w, 256);
	CHECK(ns_name_pack(w, m + 29, 480, dp, end) == 7 && m[34] == 0xc0 && m[35] == 16 && ns_name_pack(w, m + 40, 480, NULL, NULL) == 18 && ns_name_pack(w, m + 40, 10, NULL, NULL) == -1);

	u_long t = 7;
	CHECK(ns_parse_ttl("1w2d3h4m5s", &t) == 0 && t == 788645 && ns_parse_ttl("3600", &t) == 0 && t == 3600 && ns_parse_ttl("1H30M", &t) == 0 && t == 5400);
	errno = 0;
	CHECK(ns_parse_ttl("5x", &t) == -1 && errno == EINVAL && ns_parse_ttl("", &t) == -1 && ns_parse_ttl("w1", &t) == -1);
	CHECK(ns_format_ttl(0, b, 99) == 2 && IS(b, "0S") && ns_format_ttl(3661, b, 99) == 6 && IS(b, "1h1m1s") && ns_format_ttl(604800, b, 99) == 2 && IS(b, "1W") && ns_format_ttl(694861, b, 99) == 10 && IS(b, "1w1d1h1m1s") && ns_format_ttl(3661, b, 4) == -1);
	CHECK(IS(__p_time(5400), "1h30m"));
	CHECK(ns_samename("a.b", "A.B.") == 1 && ns_samename("a", "b") == 0 && ns_samedomain("x.a.b", "a.b") && ns_samedomain("a.b", "a.b.") && !ns_samedomain("xa.b", "a.b") && ns_samedomain("a", "") && !ns_subdomain("a.b", "a.b") && ns_subdomain("x.a.b", "a.b"));
	CHECK(ns_makecanon("x.y\\.", b, 99) == 0 && IS(b, "x.y\\..") && ns_makecanon("x.y...", b, 99) == 0 && IS(b, "x.y.") && ns_makecanon("abc", b, 4) == -1);
	int e = 9;
	CHECK(ns_datetosecs("20240229123456", &e) == 1709210096 && e == 0 && ns_datetosecs("2024", &e) == 0 && e == 1);
	e = 0;
	CHECK(ns_datetosecs("20241399000000", &e) == 0 && e == 1);

	static const char *names[] = {"a-b.c", "-a", "a_b", "a", "a.-b", "1.2", "a..b", "x@y", "*.a", "", "a b", "a\\.b.c", "\1"};
	static const char *want[] = {"1111", "0001", "1101", "1101", "1111", "1111", "0000", "0001", "0111", "1111", "0000", "0011", "0000"};
	for (int i = 0; i < 13; i++) {
		snprintf(b, 99, "%d%d%d%d", !!res_hnok(names[i]), !!res_ownok(names[i]), !!res_mailok(names[i]), !!res_dnok(names[i]));
		if (!IS(b, want[i])) fprintf(stderr, "\"%s\": %s, not %s\n", names[i], b, want[i]), failures++;
	}
	CHECK(IS(__p_class(1), "IN") && IS(__p_class(3), "CHAOS") && IS(__p_class(255), "ANY") && IS(__p_class(77), "77") && IS(__p_type(1), "A") && IS(__p_type(28), "AAAA") && IS(__p_type(33), "SRV") && IS(__p_type(9999), "9999"));
	CHECK(IS(__p_rcode(3), "NXDOMAIN") && IS(__p_rcode(0), "NOERROR") && IS(__p_rcode(99), "99") && IS(__p_option(RES_INIT), "init") && IS(__p_option(RES_RECURSE), "recurs"));
	CHECK(__dn_count_labels("a.b.c") == 3 && __dn_count_labels("*.a.") == 1 && __dn_count_labels("") == 0);

	u_char q[300], r[300];
	int ql = res_mkquery(0, "www.x.org", 1, 1, 0, 0, 0, q, 300), rl = res_mkquery(0, "WWW.x.org", 1, 1, 0, 0, 0, r, 300);
	CHECK(__res_nameinquery("www.X.org", 1, 1, q, q + ql) == 1 && __res_nameinquery("w", 1, 1, q, q + ql) == 0 && __res_nameinquery("www.x.org", 28, 1, q, q + ql) == 0 && __res_queriesmatch(q, q + ql, r, r + rl) == 1);
	CHECK(__res_randomid() <= 0xffff);
	res_init();
	struct sockaddr_in6 s6 = {AF_INET6};
	CHECK(CALL(int (*)(void *), __res_isourserver)(&s6) == 0);
	__res_close();
	CHECK(CALL(const char *(*)(const char *), __hostalias)("no-alias-for-this") == NULL && CALL(const char *(*)(void *, const char *, char *, size_t), __res_hostalias)(&_res, "none", b, 99) == NULL);

	FILE *f = fopen("aliases.txt", "w");
	fputs("one 1.example.org\nTwo\t2.example.org  rest\n", f);
	fclose(f);
	setenv("HOSTALIASES", "aliases.txt", 1);
	const char *real = CALL(const char *(*)(void *, const char *, char *, size_t), __res_hostalias)(&_res, "two", b, 99);
	CHECK(real && IS(real, "2.example.org"));
	real = CALL(const char *(*)(const char *), __hostalias)("ONE");
	CHECK(real && IS(real, "1.example.org") && !CALL(const char *(*)(const char *), __hostalias)("on"));
	remove("aliases.txt");

	ADD(1, 300, "\1\2\3\4");
	ADD(28, 3600, "\x20\1\xd\xb8\0\0\0\0\0\0\0\0\0\0\0\1");
	ADD(5, 60, "\1y\xc0\16");
	ADD(15, 60, "\0\12\2mx\xc0\16");
	ADD(16, 60, "\5he\"lo\2a;");
	ADD(6, 60, "\1n\xc0\16\1h\xc0\16\0\0\0\1\0\0\x0e\x10\0\0\2\x58\0\x9\x3a\x80\0\0\0\x3c");
	ADD(33, 60, "\0\1\0\2\x14\x66\1s\xc0\16");
	ADD(12, 60, "\1p\0");
	ADD(999, 60, "\1\2\xab");
	static const char *text[] = {"x.ex.\t\t\t5M IN A\t\t1.2.3.4", "x.ex.\t\t\t1H IN AAAA\t2001:db8::1", "x.ex.\t\t\t1M IN CNAME\ty.ex.", "x.ex.\t\t\t1M IN MX\t10 mx.ex.", "x.ex.\t\t\t1M IN TXT\t\"he\\\"lo\" \"a;\"",
		"x.ex.\t\t\t1M IN SOA\tn.ex. h.ex. (\n\t\t\t\t\t1\t\t; serial\n\t\t\t\t\t1H\t\t; refresh\n\t\t\t\t\t10M\t\t; retry\n\t\t\t\t\t1W\t\t; expiry\n\t\t\t\t\t1M )\t\t; minimum\n",
		"x.ex.\t\t\t1M IN SRV\t1 2 5222 s.ex.", "x.ex.\t\t\t1M IN PTR\tp.", "x.ex.\t\t\t1M IN TYPE999\t\\# 3 (\n\t01 02 ab )\t\t\t\t\t; ..."};
	ns_msg h;
	ns_rr rr;
	CHECK(ns_initparse(msg, at, &h) == 0 && ns_msg_getflag(h, ns_f_qr) == 1 && ns_msg_getflag(h, ns_f_ra) == 1 && ns_msg_getflag(h, ns_f_rcode) == 0);
	for (int i = 0; i < 9; i++) {
		CHECK(ns_parserr(&h, ns_s_an, i, &rr) == 0);
		int n = ns_sprintrr(&h, &rr, NULL, NULL, b, sizeof b);
		if (n != (int)strlen(text[i]) || !IS(b, text[i])) fprintf(stderr, "record %d: %d <%s>\n", i, n, b), failures++;
	}
	CHECK(ns_parserr(&h, ns_s_an, 3, &rr) == 0 && ns_sprintrr(&h, &rr, "x.ex", "ex", b, sizeof b) == 17 && IS(b, "\t\t\t1M IN MX\t10 mx"));
	CHECK(ns_sprintrrf(msg, at, "long-name.example.org", ns_c_in, ns_t_a, 5, (u_char *)"\1\2\3\4", 4, NULL, NULL, b, sizeof b) == 39 && IS(b, "long-name.example.org.\t5S IN A\t\t1.2.3.4"));
	errno = 0;
	CHECK(ns_sprintrr(&h, &rr, NULL, NULL, b, 6) == -1 && errno == ENOSPC);
	DONE();
}

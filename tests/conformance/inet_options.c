// cflags: -Wl,--no-as-needed -lresolv
// IPv6 options (RFC 3542 and the older RFC 2292), networks, NSAP addresses and
// source filters.
#include "check.h"
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/ip6.h>
#include <sys/socket.h>
#define IS(a, b) (!strcmp(a, b))
static u_char nb[32];
static int net(const char *s, int want, int a, int b, int c, int d) {
	memset(nb, 0, 32);
	int r = inet_net_pton(AF_INET, s, nb, 4);
	int ok = r == want && (r < 0 || (nb[0] == a && nb[1] == b && nb[2] == c && nb[3] == d));
	if (!ok) fprintf(stderr, "%s: %d %d.%d.%d.%d\n", s, r, nb[0], nb[1], nb[2], nb[3]);
	return ok;
}
int main(void) {
	u_char o[64];
	char b[300];
	uint32_t v = 0x11223344, got = 0;
	uint8_t type;
	socklen_t len;
	void *data;
	// First pass counts, second pass writes.
	int n = inet6_opt_init(NULL, 0);
	n = inet6_opt_append(NULL, 0, n, 5, 6, 4, NULL);
	n = inet6_opt_append(NULL, 0, n, 7, 1, 1, NULL);
	CHECK(n == 13 && inet6_opt_finish(NULL, 0, n) == 16 && inet6_opt_init(o, 7) == -1);
	memset(o, 0xee, sizeof o);
	n = inet6_opt_init(o, 16);
	CHECK(n == 2 && o[1] == 1);
	n = inet6_opt_append(o, 16, n, 5, 6, 4, &data);
	CHECK(n == 10);
	CHECK(inet6_opt_set_val(data, 0, &v, 4) == 4 && inet6_opt_set_val(data, 4, "xy", 2) == 6);
	n = inet6_opt_append(o, 16, n, 7, 1, 1, &data);
	*(char *)data = 'z';
	CHECK(inet6_opt_finish(o, 16, n) == 16 && inet6_opt_append(o, 16, n, 7, 200, 1, &data) == -1 && inet6_opt_append(o, 16, n, 1, 1, 1, &data) == -1);
	int at = inet6_opt_next(o, 16, 0, &type, &len, &data);
	CHECK(at == 10 && type == 5 && len == 6 && inet6_opt_get_val(data, 0, &got, 4) == 4 && got == v);
	at = inet6_opt_next(o, 16, at, &type, &len, &data);
	CHECK(at == 13 && type == 7 && len == 1 && *(char *)data == 'z' && inet6_opt_next(o, 16, at, &type, &len, &data) == -1);
	CHECK(inet6_opt_find(o, 16, 0, 7, &len, &data) == 13 && len == 1 && inet6_opt_find(o, 16, 0, 9, &len, &data) == -1);

	struct in6_addr a1 = {{{1}}}, a2 = {{{2}}};
	u_char h[64], back[64];
	CHECK(inet6_rth_space(IPV6_RTHDR_TYPE_0, 2) == 40 && inet6_rth_space(9, 1) == 0 && inet6_rth_init(h, sizeof h, IPV6_RTHDR_TYPE_0, 2) == h && !inet6_rth_init(h, 10, IPV6_RTHDR_TYPE_0, 2));
	CHECK(inet6_rth_add(h, &a1) == 0 && inet6_rth_add(h, &a2) == 0 && inet6_rth_add(h, &a2) == -1 && inet6_rth_segments(h) == 2 && h[1] == 4 && h[3] == 2);
	CHECK(inet6_rth_getaddr(h, 1)->s6_addr[0] == 2 && !inet6_rth_getaddr(h, 2) && inet6_rth_reverse(h, back) == 0 && inet6_rth_getaddr(back, 0)->s6_addr[0] == 2 && inet6_rth_getaddr(back, 1)->s6_addr[0] == 1 && inet6_rth_segments(back) == 2);

	// RFC 2292, in ancillary data.
	_Alignas(8) u_char c[128];
	struct cmsghdr *cm;
	CHECK(inet6_option_space(6) == CMSG_SPACE(8) && inet6_option_space(7) == CMSG_SPACE(16) && inet6_option_init(c, &cm, IPV6_HOPOPTS) == 0 && cm->cmsg_level == IPPROTO_IPV6 && cm->cmsg_type == IPV6_HOPOPTS);
	CHECK(inet6_option_init(c, &cm, 12345) == -1);
	u_char opt[] = {5, 2, 'a', 'b'};
	CHECK(inet6_option_append(cm, opt, 4, 0) == 0);
	u_char *alloc = inet6_option_alloc(cm, 3, 4, 1);
	CHECK(alloc != NULL);
	alloc[0] = 9, alloc[1] = 1, alloc[2] = 'q';
	u_char *p = NULL;
	// The padding in front of an option counts as one.
	CHECK(inet6_option_next(cm, &p) == 0 && p && p[0] == 1 && p[1] == 0);
	CHECK(inet6_option_next(cm, &p) == 0 && p && p[0] == 5 && p[1] == 2);
	while (p && p[0] != 9 && inet6_option_next(cm, &p) == 0) {}
	CHECK(p && p[0] == 9 && p[2] == 'q');
	p = NULL;
	CHECK(inet6_option_find(cm, &p, 9) == 0 && p && p[2] == 'q');
	p = NULL;
	CHECK(inet6_option_find(cm, &p, 77) == -1);

	CHECK(net("10/8", 8, 10, 0, 0, 0) && net("192.168.1/24", 24, 192, 168, 1, 0) && net("192.168.1", 24, 192, 168, 1, 0) && net("10", 8, 10, 0, 0, 0) && net("130", 16, 130, 0, 0, 0) && net("200", 24, 200, 0, 0, 0));
	CHECK(net("224.1", 4, 224, 1, 0, 0) && net("225", 4, 225, 0, 0, 0) && net("239.1.2", 4, 239, 1, 2, 0) && net("240", 32, 240, 0, 0, 0) && net("1.2.3.4", 32, 1, 2, 3, 4) && net("10.1", 16, 10, 1, 0, 0));
	CHECK(net("0x0a01/16", 16, 10, 1, 0, 0) && net("0x0a01", 16, 10, 1, 0, 0) && net("0xa", 16, 0xa0, 0, 0, 0) && net("10.1/8", 8, 10, 1, 0, 0) && net("10/16", 16, 10, 0, 0, 0));
	errno = 0;
	CHECK(net("", -1, 0, 0, 0, 0) && errno == ENOENT && net("300.1", -1, 0, 0, 0, 0) && net("1.2.3.4/33", -1, 0, 0, 0, 0) && errno == EMSGSIZE && net("1.2.3.4.5", -1, 0, 0, 0, 0) && net("1.2/x", -1, 0, 0, 0, 0));
	CHECK(inet_net_pton(AF_INET6, "2001:db8::/32", nb, 16) == -1 && errno == EAFNOSUPPORT);
	u_char ten[4] = {10, 1, 2, 3};
	CHECK(IS(inet_net_ntop(AF_INET, ten, 0, b, 99), "0/0") && IS(inet_net_ntop(AF_INET, ten, 8, b, 99), "10/8") && IS(inet_net_ntop(AF_INET, ten, 9, b, 99), "10.0/9") && IS(inet_net_ntop(AF_INET, ten, 32, b, 99), "10.1.2.3/32"));
	errno = 0;
	CHECK(!inet_net_ntop(AF_INET, ten, 33, b, 99) && errno == EINVAL && !inet_net_ntop(AF_INET, ten, 24, b, 6) && errno == EMSGSIZE);
	CHECK(IS(inet_neta(0x0a000000, b, 99), "10") && IS(inet_neta(0x0a010000, b, 99), "10.1") && IS(inet_neta(0, b, 99), "0.0.0.0") && IS(inet_neta(0x01020304, b, 99), "1.2.3.4") && IS(inet_neta(0x0a000100, b, 99), "10.1") && !inet_neta(0x01020304, b, 5));
	CHECK(inet_nsap_addr("47.0005+8/0", nb, 32) == 0 && inet_nsap_addr("47.0005+80", nb, 32) == 4 && nb[0] == 0x47 && nb[3] == 0x80 && inet_nsap_addr("0x47", nb, 32) == 0 && inet_nsap_addr("4z", nb, 32) == 0 && inet_nsap_addr("470", nb, 32) == 0);
	inet_nsap_addr("4700058001", nb, 32);
	CHECK(IS(inet_nsap_ntoa(5, nb, b), "47.0005.8001"));

	int s = socket(AF_INET, SOCK_DGRAM, 0);
	struct in_addr group = {htonl(0xe0010203)}, iface = {htonl(INADDR_LOOPBACK)}, src[4] = {{htonl(0x01020304)}};
	uint32_t mode = 9, count = 4;
	CHECK(setsockopt(s, IPPROTO_IP, IP_ADD_MEMBERSHIP, &(struct ip_mreq){group, iface}, sizeof(struct ip_mreq)) == 0);
	CHECK(setipv4sourcefilter(s, iface, group, MCAST_EXCLUDE, 1, src) == 0);
	src[0].s_addr = 0;
	CHECK(getipv4sourcefilter(s, iface, group, &mode, &count, src) == 0 && mode == MCAST_EXCLUDE && count == 1 && src[0].s_addr == htonl(0x01020304));
	struct sockaddr_in g = {AF_INET, 0, group};
	struct sockaddr_storage ss[4] = {0};
	((struct sockaddr_in *)ss)->sin_family = AF_INET;
	((struct sockaddr_in *)ss)->sin_addr.s_addr = htonl(0x05060708);
	CHECK(setsourcefilter(s, 1, (void *)&g, sizeof g, MCAST_EXCLUDE, 1, ss) == 0);
	count = 4;
	memset(ss, 0, sizeof ss);
	CHECK(getsourcefilter(s, 1, (void *)&g, sizeof g, &mode, &count, ss) == 0 && count == 1 && ((struct sockaddr_in *)ss)->sin_addr.s_addr == htonl(0x05060708));
	CHECK(getsourcefilter(-1, 1, (void *)&g, sizeof g, &mode, &count, ss) == -1 && errno == EBADF);
	DONE();
}

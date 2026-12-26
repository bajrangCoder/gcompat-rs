// cflags: -lresolv
// Talks to a tiny name server inside the test, so no network is needed.
#include "check.h"
#include <arpa/inet.h>
#include <arpa/nameser.h>
#include <netdb.h>
#include <pthread.h>
#include <resolv.h>
static int server;
// Answers every A question for a name that ends in .test with 192.0.2.7.
static void *serve(void *arg) {
	unsigned char q[600];
	struct sockaddr_in from;
	for (;;) {
		socklen_t len = sizeof from;
		ssize_t n = recvfrom(server, q, 512, 0, (void *)&from, &len);
		if (n < 12) return arg;
		int known = memmem(q, n, "\4test\0", 6) != NULL;
		q[2] |= 0x80, q[3] = known ? 0x80 : 0x83;
		q[7] = known, q[9] = q[11] = 0;
		int end = 12;
		while (q[end]) end += q[end] + 1;
		n = end + 5;
		if (known) {
			memcpy(q + n, "\xc0\x0c\0\1\0\1\0\0\0\x3c\0\4\xc0\0\2\7", 16);
			n += 16;
		}
		sendto(server, q, n, 0, (void *)&from, len);
	}
}
static int address(const unsigned char *a, int n) {
	return n > 16 && !memcmp(a + n - 4, "\xc0\0\2\7", 4);
}
int main(void) {
	struct sockaddr_in at = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	socklen_t len = sizeof at;
	server = socket(AF_INET, SOCK_DGRAM, 0);
	bind(server, (void *)&at, sizeof at);
	getsockname(server, (void *)&at, &len);
	pthread_t t;
	pthread_create(&t, NULL, serve, NULL);
	struct __res_state s;
	unsigned char q[512], a[512];
	memset(&s, 0, sizeof s);
	CHECK(CALL(int (*)(res_state), __res_ninit)(&s) == 0 && (s.options & RES_INIT));
	s.nscount = 1;
	s.nsaddr_list[0] = at;
	s.retrans = 1, s.retry = 2;
	int n = res_nquery(&s, "host.test", ns_c_in, ns_t_a, a, sizeof a);
	CHECK(address(a, n));
	n = res_nquerydomain(&s, "host", "test", ns_c_in, ns_t_a, a, sizeof a);
	CHECK(address(a, n));
	strcpy(s.defdname, "test");
	s.dnsrch[0] = s.defdname, s.dnsrch[1] = NULL;
	n = res_nsearch(&s, "host", ns_c_in, ns_t_a, a, sizeof a);
	CHECK(address(a, n));
	n = res_nmkquery(&s, ns_o_query, "host.test", ns_c_in, ns_t_a, NULL, 0, NULL, q, sizeof q);
	CHECK(n == 27);
	n = res_nsend(&s, q, n, a, sizeof a);
	CHECK(address(a, n));
	CHECK(res_nquery(&s, "host.nowhere", ns_c_in, ns_t_a, a, sizeof a) == -1 && s.res_h_errno == HOST_NOT_FOUND);
	CHECK(((int (*)(const char *, int, int, unsigned char *, int))need("__res_search"))("a..b", ns_c_in, ns_t_a, a, sizeof a) == -1);
	CALL(void (*)(res_state), __res_nclose)(&s);
	DONE();
}

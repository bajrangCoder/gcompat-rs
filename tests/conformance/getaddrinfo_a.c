#include "check.h"
#include <netdb.h>
#include <signal.h>
#include <arpa/inet.h>
static void *got;
static void done(union sigval v) { __atomic_store_n(&got, v.sival_ptr, __ATOMIC_SEQ_CST); }
int main(void) {
	struct addrinfo h = {.ai_flags = AI_NUMERICHOST, .ai_socktype = SOCK_STREAM};
	struct gaicb a = {.ar_name = "127.0.0.5", .ar_request = &h}, b = {.ar_name = "not an address", .ar_request = &h};
	struct gaicb *list[] = {&a, NULL, &b};
	CHECK(getaddrinfo_a(GAI_WAIT, list, 3, NULL) == 0);
	CHECK(gai_error(&a) == 0 && gai_error(&b) == EAI_NONAME);
	CHECK(a.ar_result && ((struct sockaddr_in *)a.ar_result->ai_addr)->sin_addr.s_addr == inet_addr("127.0.0.5"));
	freeaddrinfo(a.ar_result);
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = done, .sigev_value.sival_ptr = &a};
	struct gaicb *one[] = {&a};
	a.ar_result = NULL;
	CHECK(getaddrinfo_a(GAI_NOWAIT, one, 1, &e) == 0);
	struct timespec t = {2, 0};
	while (gai_error(&a) == EAI_INPROGRESS) {
		int r = gai_suspend((const struct gaicb *const *)one, 1, &t);
		CHECK(r == 0 || r == EAI_ALLDONE || r == EAI_INTR);
	}
	CHECK(gai_error(&a) == 0 && gai_suspend((const struct gaicb *const *)one, 1, &t) == EAI_ALLDONE);
	for (int i = 0; i < 200 && !__atomic_load_n(&got, __ATOMIC_SEQ_CST); i++) usleep(10000);
	CHECK(got == &a && gai_cancel(&a) == EAI_ALLDONE);
	CHECK(getaddrinfo_a(7, one, 1, NULL) == EAI_SYSTEM && errno == EINVAL);
	DONE();
}

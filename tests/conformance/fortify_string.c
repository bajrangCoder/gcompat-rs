// What -D_FORTIFY_SOURCE turns string calls into. A size that is too small
// must end the process with SIGABRT.
#include "check.h"
#include <string.h>
int main(void) {
	char b[8], s[] = "abc";
	void *(*mcpy)(void *, const void *, size_t, size_t) = need("__memcpy_chk");
	void *(*mmove)(void *, const void *, size_t, size_t) = need("__memmove_chk");
	void *(*mpcpy)(void *, const void *, size_t, size_t) = need("__mempcpy_chk");
	void *(*mset)(void *, int, size_t, size_t) = need("__memset_chk");
	void (*bzero_)(void *, size_t, size_t) = need("__explicit_bzero_chk");
	char *(*scpy)(char *, const char *, size_t) = need("__strcpy_chk");
	char *(*pcp)(char *, const char *, size_t) = need("__stpcpy_chk");
	char *(*scat)(char *, const char *, size_t) = need("__strcat_chk");
	char *(*sncpy)(char *, const char *, size_t, size_t) = need("__strncpy_chk");
	char *(*pncpy)(char *, const char *, size_t, size_t) = need("__stpncpy_chk");
	char *(*sncat)(char *, const char *, size_t, size_t) = need("__strncat_chk");
	size_t (*lcpy)(char *, const char *, size_t, size_t) = need("__strlcpy_chk");
	size_t (*lcat)(char *, const char *, size_t, size_t) = need("__strlcat_chk");
	CHECK(mcpy(b, s, 4, 8) == b && !strcmp(b, "abc"));
	CHECK(mmove(b + 1, b, 4, 7) == b + 1 && !strcmp(b, "aabc"));
	CHECK(mpcpy(b, s, 4, 8) == b + 4);
	CHECK(mset(b, 'x', 8, 8) == b && b[7] == 'x');
	bzero_(b, 8, 8);
	CHECK(b[0] == 0 && b[7] == 0);
	CHECK(scpy(b, s, 4) == b && pcp(b, s, 4) == b + 3);
	CHECK(scat(b, "de", 6) == b && !strcmp(b, "abcde"));
	CHECK(sncpy(b, s, 8, 8) == b && b[7] == 0 && pncpy(b, s, 2, 8) == b + 2);
	strcpy(b, "a");
	CHECK(sncat(b, "bcdef", 2, 8) == b && !strcmp(b, "abc"));
	CHECK(lcpy(b, "123", 8, 8) == 3 && lcat(b, "45", 8, 8) == 5 && !strcmp(b, "12345"));
	ABORTS(mcpy(b, s, 4, 3));
	ABORTS(mmove(b, s, 4, 3));
	ABORTS(mpcpy(b, s, 4, 3));
	ABORTS(mset(b, 0, 4, 3));
	ABORTS(bzero_(b, 4, 3));
	ABORTS(scpy(b, s, 3));
	ABORTS(pcp(b, s, 3));
	ABORTS(strcpy(b, "ab"); scat(b, s, 5));
	ABORTS(sncpy(b, s, 4, 3));
	ABORTS(pncpy(b, s, 4, 3));
	ABORTS(strcpy(b, "ab"); sncat(b, s, 3, 5));
	ABORTS(lcpy(b, s, 4, 3));
	ABORTS(lcat(b, s, 4, 3));
	DONE();
}

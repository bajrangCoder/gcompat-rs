#include "check.h"
#include <wchar.h>
int main(void) {
	char b[32] = "abc,def", *p = b;
	CHECK(CALL(int (*)(const void *, const void *, size_t), __memcmpeq)("aa", "aa", 2) == 0);
	CHECK(CALL(int (*)(const void *, const void *, size_t), __memcmpeq)("aa", "ab", 2) != 0);
	CHECK(CALL(size_t (*)(const char *, int, int), __strcspn_c2)("xyz,;", ';', ',') == 3);
	SAME(CALL(char *(*)(char **, const char *), __strsep_g)(&p, ","), "abc");
	SAME(p, "def");
	CHECK(rawmemchr("abc", 'c') == strchr("abc", 'c') || *(char *)rawmemchr("abc", 'c') == 'c');
	strcpy(b, "hello");
	CHECK(memfrob(b, 5) == b && b[0] == ('h' ^ 42) && !memcmp(memfrob(b, 5), "hello", 5));
	int sum = 0;
	CHECK(strfry(b) == b && strlen(b) == 5);
	for (int i = 0; i < 5; i++) sum += b[i];
	CHECK(sum == 'h' + 'e' + 'l' + 'l' + 'o');
	CHECK(rpmatch("yes") == 1 && rpmatch("No") == 0 && rpmatch("maybe") == -1);
	wchar_t w[4] = L"xxx";
	CHECK(wcslcpy(w, L"abcdef", 4) == 6 && !wcscmp(w, L"abc"));
	wcscpy(w, L"a");
	CHECK(wcslcat(w, L"bcd", 4) == 4 && !wcscmp(w, L"abc"));
	CHECK(wmempcpy(w, L"zz", 2) == w + 2 && !wcscmp(w, L"zzc"));
	DONE();
}

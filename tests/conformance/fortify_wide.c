// The wide and multibyte versions. Sizes count elements of the destination.
#include "check.h"
#include <stdarg.h>
#include <wchar.h>
int main(void) {
	wchar_t b[8], s[] = L"abc";
	char n[16];
	wchar_t *(*mcpy)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wmemcpy_chk");
	wchar_t *(*mmove)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wmemmove_chk");
	wchar_t *(*mpcpy)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wmempcpy_chk");
	wchar_t *(*mset)(wchar_t *, wchar_t, size_t, size_t) = need("__wmemset_chk");
	wchar_t *(*cpy)(wchar_t *, const wchar_t *, size_t) = need("__wcscpy_chk");
	wchar_t *(*pcpy)(wchar_t *, const wchar_t *, size_t) = need("__wcpcpy_chk");
	wchar_t *(*cat)(wchar_t *, const wchar_t *, size_t) = need("__wcscat_chk");
	wchar_t *(*ncpy)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wcsncpy_chk");
	wchar_t *(*pncpy)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wcpncpy_chk");
	wchar_t *(*ncat)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wcsncat_chk");
	size_t (*lcpy)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wcslcpy_chk");
	size_t (*lcat)(wchar_t *, const wchar_t *, size_t, size_t) = need("__wcslcat_chk");
	CHECK(mcpy(b, s, 4, 8) == b && !wcscmp(b, L"abc") && mmove(b, s, 4, 8) == b);
	CHECK(mpcpy(b, s, 4, 8) == b + 4 && mset(b, L'x', 8, 8) == b && b[7] == L'x');
	CHECK(cpy(b, s, 4) == b && pcpy(b, s, 4) == b + 3 && cat(b, L"de", 8) == b && !wcscmp(b, L"abcde"));
	CHECK(ncpy(b, s, 8, 8) == b && b[7] == 0 && pncpy(b, s, 2, 8) == b + 2);
	wcscpy(b, L"a");
	CHECK(ncat(b, L"bcdef", 2, 8) == b && !wcscmp(b, L"abc"));
	CHECK(lcpy(b, L"123", 8, 8) == 3 && lcat(b, L"45", 8, 8) == 5 && !wcscmp(b, L"12345"));
	ABORTS(mcpy(b, s, 4, 3));
	ABORTS(mmove(b, s, 4, 3));
	ABORTS(mpcpy(b, s, 4, 3));
	ABORTS(mset(b, 0, 4, 3));
	ABORTS(cpy(b, s, 3));
	ABORTS(pcpy(b, s, 3));
	ABORTS(wcscpy(b, L"ab"); cat(b, s, 5));
	ABORTS(ncpy(b, s, 4, 3));
	ABORTS(pncpy(b, s, 4, 3));
	ABORTS(wcscpy(b, L"ab"); ncat(b, s, 3, 5));
	ABORTS(lcpy(b, s, 4, 3));
	ABORTS(lcat(b, s, 4, 3));

	size_t (*mbs)(wchar_t *, const char *, size_t, size_t) = need("__mbstowcs_chk");
	size_t (*wcs)(char *, const wchar_t *, size_t, size_t) = need("__wcstombs_chk");
	size_t (*mbsr)(wchar_t *, const char **, size_t, mbstate_t *, size_t) = need("__mbsrtowcs_chk");
	size_t (*mbsn)(wchar_t *, const char **, size_t, size_t, mbstate_t *, size_t) = need("__mbsnrtowcs_chk");
	size_t (*wcsr)(char *, const wchar_t **, size_t, mbstate_t *, size_t) = need("__wcsrtombs_chk");
	size_t (*wcsn)(char *, const wchar_t **, size_t, size_t, mbstate_t *, size_t) = need("__wcsnrtombs_chk");
	size_t (*wcr)(char *, wchar_t, mbstate_t *, size_t) = need("__wcrtomb_chk");
	int (*wct)(char *, wchar_t, size_t) = need("__wctomb_chk");
	const char *m = "xyz";
	const wchar_t *w = L"xyz";
	mbstate_t st = {0};
	CHECK(mbs(b, m, 8, 8) == 3 && !wcscmp(b, L"xyz") && wcs(n, w, 16, 16) == 3 && !strcmp(n, "xyz"));
	CHECK(mbsr(b, &m, 8, &st, 8) == 3 && m == NULL);
	m = "xyz";
	CHECK(mbsn(b, &m, 2, 8, &st, 8) == 2);
	CHECK(wcsr(n, &w, 16, &st, 16) == 3 && w == NULL);
	w = L"xyz";
	CHECK(wcsn(n, &w, 2, 16, &st, 16) == 2 && wcr(n, L'q', &st, 16) == 1 && wct(n, L'q', 16) == 1);
	m = "xyz", w = L"xyz";
	ABORTS(mbs(b, "xyz", 4, 3));
	ABORTS(wcs(n, L"xyz", 4, 3));
	ABORTS(mbsr(b, &m, 4, &st, 3));
	ABORTS(mbsn(b, &m, 4, 4, &st, 3));
	ABORTS(wcsr(n, &w, 4, &st, 3));
	ABORTS(wcsn(n, &w, 4, 4, &st, 3));
	ABORTS(wcr(n, L'q', &st, 0));
	ABORTS(wct(n, L'q', 0));
	DONE();
}

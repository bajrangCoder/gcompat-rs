#include "check.h"
#include <regex.h>
static struct re_registers r;
// Finds `p` in `s`; the result lists all groups as start,end pairs.
static const char *find(reg_syntax_t syntax, const char *p, const char *s) {
	static char out[128];
	struct re_pattern_buffer b = {0};
	re_set_syntax(syntax);
	const char *e = re_compile_pattern(p, strlen(p), &b);
	if (e) return "error";
	int at = re_search(&b, s, strlen(s), 0, strlen(s), &r);
	if (at < 0) sprintf(out, "%d", at);
	else {
		out[0] = 0;
		for (int i = 0; i <= b.re_nsub; i++) sprintf(out + strlen(out), "%s%d,%d", i ? " " : "", r.start[i], r.end[i]);
		if (r.start[0] != at || r.start[b.re_nsub + 1] != -1) return "inconsistent";
	}
	regfree(&b);
	return out;
}
int main(void) {
	reg_syntax_t E = RE_SYNTAX_POSIX_EXTENDED, B = RE_SYNTAX_POSIX_BASIC, G = RE_SYNTAX_EMACS, W = RE_SYNTAX_POSIX_EGREP;
	SAME(find(E, "a+b", "xaab"), "1,4");
	SAME(find(E, "(a|ab)(c|bcd)(d*)", "abcd"), "0,4 0,1 1,4 4,4");
	SAME(find(E, "(a*)(b|abc)", "abc"), "0,3 0,0 0,3");
	SAME(find(E, "x{2,3}", "axxxxb"), "1,4");
	SAME(find(E, "(ab){2}", "zababab"), "1,5 3,5");
	SAME(find(E, "^b$", "a\nb\nc"), "2,3");
	SAME(find(E, "(a)\\1", "xaa"), "1,3 1,2");
	SAME(find(E, "([a-c]+)-\\1", "abc-ab bc-bc"), "7,12 7,9");
	SAME(find(E, "[[:digit:]]+[^[:space:]]", "ab 12x "), "3,6");
	SAME(find(E, "nothing", "here"), "-1");
	SAME(find(E, "a**", "baa"), "0,0");
	SAME(find(E, "(", "x"), "error");
	SAME(find(E, "[a", "x"), "error");
	SAME(find(E, "a{2,1}", "x"), "error");
	SAME(find(E, "\\bfoo\\b", "a foo b"), "2,5");
	SAME(find(E, "\\w+\\W\\w+", "one two"), "0,7");
	SAME(find(E, "\\<t", "at to"), "3,4");
	SAME(find(B, "a\\{2\\}\\(b\\)", "aaab"), "1,4 3,4");
	SAME(find(B, "a+", "aa+"), "1,3");
	SAME(find(B, "*a", "x*a"), "1,3");
	SAME(find(B, "a\\|b", "xb"), "1,2");
	SAME(find(G, "a+\\(b\\|c\\)", "xaac"), "1,4 3,4");
	SAME(find(G, "a|b", "xa|b"), "1,4");
	SAME(find(W, "a\nb", "xb"), "1,2");
	SAME(find(E | RE_ICASE, "ABC[d-f]", "xabcE"), "1,5");

	struct re_pattern_buffer b = {0};
	char map[256];
	unsigned char fold[256];
	b.fastmap = map;
	re_set_syntax(E);
	CHECK(re_syntax_options == E && re_compile_pattern("[xy]z", 5, &b) == NULL && re_compile_fastmap(&b) == 0);
	CHECK(map['x'] && map['y'] && !map['z']);
	CHECK(re_match(&b, "axz", 3, 0, NULL) == -1 && re_match(&b, "axz", 3, 1, NULL) == 2);
	CHECK(re_search(&b, "xz..xz", 6, 6, -6, NULL) == 4);
	CHECK(re_search_2(&b, "ax", 2, "zb", 2, 0, 4, NULL, 4) == 1 && re_search_2(&b, "ax", 2, "zb", 2, 0, 4, NULL, 2) == -1);
	CHECK(re_match_2(&b, "x", 1, "z", 1, 0, NULL, 2) == 2);
	b.not_bol = 1;
	int start[4], end[4];
	struct re_registers own;
	re_set_registers(&b, &own, 4, malloc(16), malloc(16));
	CHECK(re_search(&b, "xz", 2, 0, 2, &own) == 0 && own.num_regs == 4 && own.end[0] == 2 && own.start[1] == -1);
	b.fastmap = NULL;
	regfree(&b);
	memset(&b, 0, sizeof b);
	for (int i = 0; i < 256; i++) fold[i] = i >= 'A' && i <= 'Z' ? i + 32 : i;
	b.translate = malloc(256);
	memcpy(b.translate, fold, 256);
	CHECK(re_compile_pattern("hello", 5, &b) == NULL && re_search(&b, "Say HeLLo", 9, 0, 9, NULL) == 4);
	regfree(&b);

	// A long text in a pattern that makes naive matchers explode.
	char *big = malloc(301);
	memset(big, 'a', 300);
	big[300] = 0;
	SAME(find(E, "(a*)*b", big), "-1");
	CHECK(CALL(char *(*)(const char *), re_comp)("b+") == NULL);
	CHECK(CALL(int (*)(const char *), re_exec)("abb") == 1 && CALL(int (*)(const char *), re_exec)("xyz") == 0);
	DONE();
}

#include "check.h"
#include <regex.h>
int main(void) {
	regex_t r;
	struct { regmatch_t m[3]; long guard; } g = {.guard = 77};
	CHECK(regcomp(&r, "(a+)(b*)", REG_EXTENDED) == 0 && r.re_nsub == 2);
	CHECK(regexec(&r, "xaabb", 3, g.m, 0) == 0 && g.guard == 77);
	CHECK(g.m[0].rm_so == 1 && g.m[0].rm_eo == 5 && g.m[1].rm_so == 1 && g.m[1].rm_eo == 3 && g.m[2].rm_so == 3 && g.m[2].rm_eo == 5);
	g.m[0].rm_so = 3, g.m[0].rm_eo = 6;
	CHECK(regexec(&r, "aa.aaaa", 1, g.m, REG_STARTEND) == 0 && g.m[0].rm_so == 3 && g.m[0].rm_eo == 6);
	regmatch_t many[20];
	CHECK(regexec(&r, "ab", 20, many, 0) == 0 && many[2].rm_eo == 2 && many[3].rm_so == -1 && many[19].rm_eo == -1);
	regfree(&r);
	CHECK(regcomp(&r, "^a", REG_NOSUB) == 0 && regexec(&r, "a", 0, NULL, 0) == 0 && regexec(&r, "a", 0, NULL, REG_NOTBOL) == REG_NOMATCH);
	regfree(&r);
	DONE();
}

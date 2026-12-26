#include "check.h"
#include <getopt.h>
int main(void) {
	char *v[] = {"p", "file", "-a", "-b", "arg", "rest", NULL};
	CHECK(getopt(6, v, "ab:") == 'a' && getopt(6, v, "ab:") == 'b' && !strcmp(optarg, "arg"));
	CHECK(getopt(6, v, "ab:") == -1 && optind == 4 && !strcmp(v[4], "file") && !strcmp(v[5], "rest"));
	char *w[] = {"p", "file", "-a", NULL};
	optind = 0;
	CHECK(getopt(3, w, "+a") == -1 && optind == 1);
	optind = 0;
	CHECK(getopt(3, w, "-a") == 1 && !strcmp(optarg, "file") && getopt(3, w, "-a") == 'a');
	optind = 0;
	setenv("POSIXLY_CORRECT", "1", 1);
	CHECK(getopt(3, w, "a") == -1 && optind == 1);
	DONE();
}

#include "check.h"
#include <argz.h>
#include <envz.h>
int main(void) {
	char *v = NULL, *e;
	size_t n = 0;
	char *args[] = {"one", "two", NULL};
	CHECK(argz_create(args, &v, &n) == 0 && n == 8 && !memcmp(v, "one\0two", 8));
	CHECK(argz_count(v, n) == 2 && argz_add(&v, &n, "three") == 0 && n == 14);
	CHECK(argz_append(&v, &n, "4\0005", 4) == 0 && argz_count(v, n) == 5);
	CHECK(argz_add_sep(&v, &n, "x:y", ':') == 0 && argz_count(v, n) == 7);
	e = argz_next(v, n, NULL);
	SAME(e, "one");
	SAME(e = argz_next(v, n, e), "two");
	CHECK(argz_insert(&v, &n, e, "between") == 0);
	SAME(argz_next(v, n, v), "between");
	argz_delete(&v, &n, v);
	SAME(v, "between");
	unsigned count = 0;
	CHECK(argz_replace(&v, &n, "e", "EE", &count) == 0 && count == 2);
	char *list[16];
	argz_extract(v, n, list);
	SAME(list[0], "bEEtwEEEEn");
	CHECK(!strcmp(list[2], "thrEEEE") && list[argz_count(v, n)] == NULL);
	argz_stringify(v, n, ' ');
	SAME(v, "bEEtwEEEEn two thrEEEE 4 5 x y");
	CHECK(argz_create_sep("::a::b", ':', &v, &n) == 0 && n == 4 && !memcmp(v, "a\0b", 4));
	CHECK(argz_create_sep("a:b:", ':', &v, &n) == 0 && n == 5 && !memcmp(v, "a\0b\0", 5));
	CHECK(argz_create_sep("::", ':', &v, &n) == 0 && n == 1 && argz_create_sep("", ':', &v, &n) == 0 && n == 0);

	v = NULL, n = 0;
	CHECK(envz_add(&v, &n, "A", "1") == 0 && envz_add(&v, &n, "B", NULL) == 0 && envz_add(&v, &n, "A", "2") == 0);
	SAME(envz_get(v, n, "A"), "2");
	CHECK(envz_get(v, n, "B") == NULL && envz_entry(v, n, "B") != NULL && envz_entry(v, n, "C") == NULL);
	char *w = NULL;
	size_t m = 0;
	envz_add(&w, &m, "A", "9"), envz_add(&w, &m, "C", "3");
	CHECK(envz_merge(&v, &n, w, m, 0) == 0);
	CHECK(!strcmp(envz_get(v, n, "A"), "2") && !strcmp(envz_get(v, n, "C"), "3"));
	CHECK(envz_merge(&v, &n, w, m, 1) == 0 && !strcmp(envz_get(v, n, "A"), "9"));
	envz_strip(&v, &n);
	CHECK(envz_entry(v, n, "B") == NULL);
	envz_remove(&v, &n, "A");
	CHECK(envz_entry(v, n, "A") == NULL && envz_entry(v, n, "C") != NULL);
	DONE();
}

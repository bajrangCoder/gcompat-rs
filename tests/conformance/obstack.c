// cflags: -std=gnu17 -Wno-incompatible-pointer-types
#include "check.h"
#include <obstack.h>
#include <stdarg.h>
#define obstack_chunk_alloc malloc
#define obstack_chunk_free free
static void *get(void *n, size_t size) { ++*(int *)n; return malloc(size); }
static void put(void *n, void *p) { --*(int *)n; free(p); }
int _obstack_allocated_p(struct obstack *, void *);
static void failed(void) { _exit(5); }
static void *never(size_t n) { return NULL; }
static int v(struct obstack *o, const char *f, ...) {
	va_list ap;
	va_start(ap, f);
	int r = obstack_vprintf(o, f, ap);
	va_end(ap);
	return r;
}
int main(void) {
	struct obstack o;
	CHECK(_obstack_begin(&o, 64, 0, malloc, free));
	char *first = obstack_copy0(&o, "first", 5);
	for (int i = 0; i < 1000; i++) obstack_1grow(&o, 'a' + i % 26);
	obstack_1grow(&o, 0);
	CHECK(obstack_object_size(&o) == 1001);
	char *big = obstack_finish(&o);
	CHECK(strlen(big) == 1000 && big[999] == 'a' + 999 % 26);
	SAME(first, "first");
	CHECK(((uintptr_t)obstack_alloc(&o, 3) & obstack_alignment_mask(&o)) == 0);
	CHECK(_obstack_allocated_p(&o, first) && _obstack_allocated_p(&o, big) && !_obstack_allocated_p(&o, &o));
	CHECK(_obstack_memory_used(&o) >= 1000);
	CHECK(obstack_printf(&o, "%d-%s", 5, "x") == 3 && v(&o, "+%d", 6) == 2);
	obstack_1grow(&o, 0);
	SAME(obstack_finish(&o), "5-x+6");
	obstack_free(&o, big);
	CHECK(obstack_alloc(&o, 1) == big);
	(obstack_free)(&o, first);
	char *again = obstack_copy0(&o, "again", 5);
	CHECK(again == first);
	CALL(void (*)(struct obstack *, void *), _obstack_free)(&o, NULL);
	int live = 0;
	CHECK(_obstack_begin_1(&o, 0, 0, get, put, &live) && live == 1);
	obstack_blank(&o, 100000);
	CHECK(live == 1 || live == 2);
	_obstack_newchunk(&o, 200000);
	obstack_free(&o, NULL);
	CHECK(live == 0);
	CHECK(obstack_exit_failure == 1);
	CHECK(WEXITSTATUS(CHILD(obstack_exit_failure = 9; _obstack_begin(&o, 0, 0, never, free))) == 9);
	CHECK(WEXITSTATUS(CHILD(obstack_alloc_failed_handler = failed; _obstack_begin(&o, 0, 0, never, free))) == 5);
	DONE();
}

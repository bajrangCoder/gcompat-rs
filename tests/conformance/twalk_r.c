#include "check.h"
#include <search.h>
static int cmp(const void *a, const void *b) { return *(int *)a - *(int *)b; }
static void visit(const void *n, VISIT v, void *sum) {
	if (v == postorder || v == leaf) *(int *)sum = *(int *)sum * 10 + **(int **)n;
}
int main(void) {
	int a[] = {2, 1, 3}, sum = 0;
	void *root = NULL;
	for (int i = 0; i < 3; i++) tsearch(&a[i], &root, cmp);
	twalk_r(root, visit, &sum);
	CHECK(sum == 123);
	DONE();
}

#include "check.h"
#include <sched.h>
int main(void) {
	struct sched_param p = {.sched_priority = 5};
	CHECK(sched_getscheduler(0) == SCHED_OTHER);
	CHECK(sched_getparam(0, &p) == 0 && p.sched_priority == 0 && sched_setparam(0, &p) == 0);
	CHECK(sched_setscheduler(0, SCHED_BATCH, &p) == 0 && sched_getscheduler(0) == SCHED_BATCH);
	struct sched_attr a = {0};
	int (*get)(pid_t, struct sched_attr *, unsigned, unsigned) = need("sched_getattr");
	int (*set)(pid_t, struct sched_attr *, unsigned) = need("sched_setattr");
	CHECK(get(0, &a, sizeof a, 0) == 0 && a.sched_policy == SCHED_BATCH);
	a.sched_policy = SCHED_OTHER;
	CHECK(set(0, &a, 0) == 0 && sched_getscheduler(0) == SCHED_OTHER);
	CHECK(sched_getscheduler(-5) == -1 && errno == EINVAL);
	DONE();
}

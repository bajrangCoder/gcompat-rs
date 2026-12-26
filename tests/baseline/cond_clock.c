#define _GNU_SOURCE
#include <pthread.h>
#include <errno.h>
#include <time.h>
int main(){pthread_mutex_t m=PTHREAD_MUTEX_INITIALIZER;pthread_cond_t c=PTHREAD_COND_INITIALIZER;struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);pthread_mutex_lock(&m);return pthread_cond_clockwait(&c,&m,CLOCK_MONOTONIC,&t)!=ETIMEDOUT;}

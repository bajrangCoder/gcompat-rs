#define _GNU_SOURCE
#include <pthread.h>
#include <string.h>
int main(){pthread_attr_t a;char n[16];struct{pthread_attr_t a;long c;}g={.c=77};pthread_getattr_np(pthread_self(),&g.a);pthread_mutexattr_t m;pthread_mutexattr_init(&m);pthread_mutexattr_settype(&m,PTHREAD_MUTEX_RECURSIVE);pthread_mutexattr_setrobust(&m,PTHREAD_MUTEX_ROBUST);struct{pthread_mutex_t m;long c;}q={.c=99};pthread_mutex_init(&q.m,&m);pthread_mutex_lock(&q.m);if(pthread_mutex_lock(&q.m))return 1;return !(g.c==77&&q.c==99);}

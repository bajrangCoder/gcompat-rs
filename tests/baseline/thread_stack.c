#include <pthread.h>
#include <string.h>
#include <stdio.h>
__attribute__((noinline)) static int deep(int n){volatile char b[4096];memset((void*)b,n,4096);return n?deep(n-1)+b[5]*0:0;}
static void*t(void*a){return (void*)(long)deep(1000);}
int main(){pthread_t p;pthread_create(&p,0,t,0);pthread_join(p,0);return 0;}

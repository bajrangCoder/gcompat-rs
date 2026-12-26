#include <malloc.h>
#include <stdlib.h>
int main(){void*volatile p=malloc(100);malloc_trim(0);mallopt(M_ARENA_MAX,1);struct mallinfo2 m=mallinfo2();return m.arena==0;}

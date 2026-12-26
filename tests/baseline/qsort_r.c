#define _GNU_SOURCE
#include <stdlib.h>
static int f(const void*a,const void*b,void*c){return *(int*)a-*(int*)b;}
int main(){int a[]={3,1,2};qsort_r(a,3,4,f,0);return !(a[0]==1&&a[2]==3);}

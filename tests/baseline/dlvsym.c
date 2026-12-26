#define _GNU_SOURCE
#include <dlfcn.h>
int main(){return !dlvsym(RTLD_DEFAULT,"memcpy","GLIBC_2.17");}

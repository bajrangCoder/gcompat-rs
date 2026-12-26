#define _GNU_SOURCE
#include <dlfcn.h>
int main(){return !dlmopen(LM_ID_NEWLM,"libm.so.6",RTLD_NOW);}

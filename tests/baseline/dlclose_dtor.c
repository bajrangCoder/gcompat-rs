#include <dlfcn.h>
int main(){void*h=dlopen("libz.so.1",RTLD_NOW);if(!h)return 2;dlclose(h);return dlopen("libz.so.1",RTLD_NOW|RTLD_NOLOAD)!=0;}

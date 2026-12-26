#include <malloc.h>
#include <stdlib.h>
int main(){return malloc_usable_size(malloc(100))<100;}

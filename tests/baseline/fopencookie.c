#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
static int n;static ssize_t wr(void*c,const char*b,size_t l){n+=l;return l;}
int main(){cookie_io_functions_t f={.write=wr};FILE*o=fopencookie(0,"w",f);fputs("abc",o);fclose(o);return n!=3;}

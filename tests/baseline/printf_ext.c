#define _GNU_SOURCE
#include <printf.h>
#include <stdio.h>
#include <string.h>
static int o(FILE*f,const struct printf_info*i,const void*const*a){return fprintf(f,"W");}
static int s(const struct printf_info*i,size_t n,int*t,int*z){return 0;}
int main(){register_printf_specifier('W',o,s);char b[9];sprintf(b,"%W");return strcmp(b,"W");}

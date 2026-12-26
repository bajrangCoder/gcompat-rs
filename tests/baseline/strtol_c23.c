#include <stdlib.h>
#include <stdio.h>
int main(int c,char**v){int x=0;sscanf("42","%d",&x);return !(strtol("123",0,10)==123&&strtoul("7",0,0)==7&&x==42);}

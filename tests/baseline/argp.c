#include <argp.h>
int main(int c,char**v){struct argp a={0};return argp_parse(&a,c,v,0,0,0);}

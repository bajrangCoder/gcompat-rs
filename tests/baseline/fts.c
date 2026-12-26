#include <fts.h>
int main(){char*p[]={"/etc",0};FTS*f=fts_open(p,FTS_PHYSICAL,0);int n=0;while(fts_read(f))n++;return n<3;}

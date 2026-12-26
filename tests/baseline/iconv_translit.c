#include <iconv.h>
#include <string.h>
int main(){iconv_t c=iconv_open("ASCII//TRANSLIT","UTF-8");if(c==(iconv_t)-1)return 1;char i[]="\xe2\x80\x9chi",o[32]={0},*a=i,*b=o;size_t x=strlen(i),y=31;return iconv(c,&a,&x,&b,&y)==(size_t)-1;}

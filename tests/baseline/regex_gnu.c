#define _GNU_SOURCE
#include <regex.h>
#include <string.h>
int main(){struct re_pattern_buffer b;memset(&b,0,sizeof b);re_syntax_options=RE_SYNTAX_POSIX_EXTENDED;if(re_compile_pattern("a+b",3,&b))return 1;return re_search(&b,"xaab",4,0,4,0)!=1;}

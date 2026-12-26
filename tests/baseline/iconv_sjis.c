#include <iconv.h>
int main(){iconv_t c=iconv_open("UTF-8","SHIFT_JIS");return c==(iconv_t)-1;}

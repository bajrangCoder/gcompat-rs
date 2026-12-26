#include <execinfo.h>
int main(){void*b[16];return backtrace(b,16)<1;}

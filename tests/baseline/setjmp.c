#include <setjmp.h>
#include <signal.h>
static sigjmp_buf j;static void h(int s){siglongjmp(j,1);}
int main(){signal(SIGSEGV,h);if(!sigsetjmp(j,1)){*(volatile int*)0=1;return 1;}return 0;}

#include <ucontext.h>
static ucontext_t a,b;static int x;static char s[65536];static void f(){x=1;swapcontext(&b,&a);}
int main(){getcontext(&b);b.uc_stack.ss_sp=s;b.uc_stack.ss_size=sizeof s;b.uc_link=&a;makecontext(&b,f,0);swapcontext(&a,&b);return x!=1;}

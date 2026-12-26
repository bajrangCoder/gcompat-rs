#define _GNU_SOURCE
#include <unistd.h>
#include <fcntl.h>
int main(){int f=open("/dev/null",0);close_range(f,f,0);return fcntl(f,F_GETFD)!=-1;}

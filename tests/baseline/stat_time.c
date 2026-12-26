#include <sys/stat.h>
#include <time.h>
#include <stdlib.h>
int main(){struct stat s;setenv("TZ","Asia/Kolkata",1);tzset();time_t t=0;return stat("/etc",&s)||!S_ISDIR(s.st_mode)||localtime(&t)->tm_hour!=5;}

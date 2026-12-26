#define _GNU_SOURCE
#include <netdb.h>
int main(){struct gaicb g={.ar_name="localhost"},*l[]={&g};return getaddrinfo_a(GAI_WAIT,l,1,0);}

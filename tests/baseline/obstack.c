#include <obstack.h>
#include <stdlib.h>
#include <string.h>
#define obstack_chunk_alloc malloc
#define obstack_chunk_free free
int main(){struct obstack o;obstack_init(&o);char*s=obstack_copy0(&o,"hi",2);return strcmp(s,"hi");}

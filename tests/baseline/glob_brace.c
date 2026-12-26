#define _GNU_SOURCE
#include <glob.h>
int main(){glob_t g;return glob("/{etc,usr}",GLOB_BRACE,0,&g)||g.gl_pathc!=2;}

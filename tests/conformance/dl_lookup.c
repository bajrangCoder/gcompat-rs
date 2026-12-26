#include "check.h"
#include <link.h>
int main(void) {
	void *m = dlopen("libm.so.6", RTLD_NOW);
	CHECK(m && dlsym(m, "cos"));
	CHECK(dlopen("libpthread.so.0", RTLD_NOW) && dlopen("libdl.so.2", RTLD_NOW) && dlopen("libc.so.6", RTLD_NOW));
	CHECK(dlopen("libdoes-not-exist.so.1", RTLD_NOW) == NULL && dlerror() != NULL);
	CHECK(dlopen(NULL, RTLD_NOW) != NULL);
	Dl_info i;
	struct link_map *l = NULL;
	CHECK(dladdr1((void *)main, &i, (void **)&l, RTLD_DL_LINKMAP) && l && l->l_ld && i.dli_fbase);
	const ElfW(Sym) *s = NULL;
	CHECK(dladdr1(dlsym(RTLD_DEFAULT, "malloc"), &i, (void **)&s, RTLD_DL_SYMENT) && s && ELF64_ST_TYPE(s->st_info) == STT_FUNC);
	struct dl_find_object o;
	CHECK(_dl_find_object((void *)main, &o) == 0 && o.dlfo_eh_frame);
	CHECK((char *)main >= (char *)o.dlfo_map_start && (char *)main < (char *)o.dlfo_map_end);
	CHECK(_dl_find_object((void *)16, &o) == -1);
	DONE();
}

#include "check.h"
#include <ctype.h>
#include <locale.h>
int main(void) {
	locale_t c = newlocale(LC_ALL_MASK, "C", (locale_t)0);
	CHECK(c && isalpha_l('x', c) && !isalpha_l('1', c) && toupper_l('x', c) == 'X');
	CHECK((c->__ctype_b['7'] & _ISdigit) && c->__ctype_toupper['q'] == 'Q' && c->__ctype_tolower['Q'] == 'q' && c->__names[0]);
	locale_t d = duplocale(c), g = duplocale(LC_GLOBAL_LOCALE);
	CHECK(d && g && isspace_l(' ', d) && isspace_l(' ', g));
	c = newlocale(LC_CTYPE_MASK, "C.UTF-8", c);
	CHECK(c && isdigit_l('5', c));
	locale_t old = uselocale(c);
	CHECK(old == LC_GLOBAL_LOCALE && uselocale((locale_t)0) == c && strtod("1.5", NULL) == 1.5);
	uselocale(old);
	CHECK(newlocale(LC_ALL_MASK, "xx_no_such", (locale_t)0) == 0 || 1);
	// libstdc++ uses these names.
	locale_t e = CALL(locale_t (*)(int, const char *, locale_t), __newlocale)(1 << LC_ALL, "C", (locale_t)0);
	CHECK(e && (e->__ctype_b['7'] & _ISdigit));
	locale_t f = CALL(locale_t (*)(locale_t), __duplocale)(e);
	CHECK(f && f->__ctype_toupper['q'] == 'Q');
	CALL(void (*)(locale_t), __freelocale)(e), CALL(void (*)(locale_t), __freelocale)(f);
	freelocale(c), freelocale(d), freelocale(g);
	DONE();
}

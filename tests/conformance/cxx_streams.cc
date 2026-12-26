// The size of a std::filebuf depends on pthread_mutex_t, and std::ctype reads
// character tables whose layout belongs to the C library.
#include <cstdio>
#include <fstream>
#include <locale>
#include <regex>
#include <string>
#define CHECK(e) if (!(e)) return printf("cxx_streams.cc:%d: %s\n", __LINE__, #e), 1
int main() {
	{
		std::ofstream o("/tmp/cxx_streams.txt");
		o << "line " << 7 << "\n";
	}
	std::ifstream i("/tmp/cxx_streams.txt");
	std::string word;
	int n = 0;
	i >> word >> n;
	CHECK(word == "line" && n == 7);
	auto &c = std::use_facet<std::ctype<char>>(std::locale::classic());
	CHECK(c.is(std::ctype_base::space, ' ') && c.is(std::ctype_base::alpha, 'a') && !c.is(std::ctype_base::digit, 'a'));
	CHECK(c.toupper('a') == 'A' && c.tolower('A') == 'a');
	CHECK(std::regex_match("ab12", std::regex("[[:alpha:]]+\\d+")));
}

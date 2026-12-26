#include <thread>
#include <regex>
#include <filesystem>
#include <locale>
int main(){int x=0;std::thread t([&]{try{throw 1;}catch(int){x=1;}});t.join();return !(x&&std::regex_match("ab",std::regex("a.*"))&&std::filesystem::exists("/etc"));}

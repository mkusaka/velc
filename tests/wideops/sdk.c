#include <wchar.h>
int main(void) {
 wchar_t output[10]=L"x";
 if(wcscat(output,L"ab")!=output||wcsncat(output,L"cde",2)!=output||wcscmp(output,L"xabcd"))return 1;
 if(wcsspn(output,L"xab")!=3||wcscspn(output,L"db")!=2||wcspbrk(output,L"d")!=output+4)return 2;
 wchar_t *next;
 if(wcstok(output,L"b",&next)!=output||wcscmp(output,L"xa"))return 3;
 if(wcstok(0,L"b",&next)!=output+3||wcscmp(output+3,L"cd")||next)return 4;
 return wcstok(0,L"b",&next)!=0;
}

#include <wchar.h>
int main(void) {
 wchar_t *end=0;
 long double x=wcstold(L"0x1.0000000000000002p0!",&end);
 if(x!=1.0L+0x1p-63L||*end!=L'!')return 1;
 if(wcstod(L" -1.25R",&end)!=-1.25||*end!=L'R')return 2;
 if(wcstof(L" 0x1.8p0;", &end)!=1.5f||*end!=L';')return 3;
 return wcstod(L"3.5",0)!=3.5;
}

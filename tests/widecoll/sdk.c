#include <locale.h>
#include <stdlib.h>
#include <wchar.h>
int main(void){
 wchar_t b[4];
 if(wcsxfrm(b,L"abc",2)!=3||b[0]!=L'a'||b[1]!=0)return 1;
 if(wcscoll(L"\x00e9",L"z")<=0)return 2;
 if(wcscasecmp(L"\x00e9",L"\x00c9")||wcsncasecmp(L"AB!",L"ab?",2))return 3;
 locale_t l=newlocale(LC_ALL_MASK,"C.UTF-8",0);
 if(!l)return 4;
 if(wcscoll_l(L"w",L"x",l)>=0||wcsxfrm_l(b,L"ab",4,l)!=2||wcscmp(b,L"ab"))return 5;
 if(wcscasecmp_l(L"A",L"a",l)||wcsncasecmp_l(L"AB!",L"ab?",2,l))return 6;
 wchar_t *fresh=wcsdup(b);
 if(!fresh||fresh==b||wcscmp(fresh,b))return 7;
 free(fresh);freelocale(l);return 0;
}

#include <wchar.h>
#ifndef TEST_ISO
static int (*scalar)(wchar_t)=wcwidth;
static int (*span)(const wchar_t *,size_t)=wcswidth;
int main(void){
    return scalar(L' ')!=1 || scalar(0x301)!=0 || scalar(0x4e00)!=2 ||
        span(L"A\u0301\u4e00",3)!=3 || span(L"A\u0301\u4e00",2)!=1;
}
#else
static int wcwidth;
static int wcswidth;
int main(void){return wcwidth+wcswidth;}
#endif

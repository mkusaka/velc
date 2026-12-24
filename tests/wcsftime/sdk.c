#include <wchar.h>
#include <time.h>
#ifdef TEST_POSIX
#include <locale.h>
#endif
int main(void){
    time_t x=0;
    struct tm *t=gmtime(&x);
    wchar_t b[32];
    if(!t||wcsftime(b,32,L"%Y\u3042%Z",t)!=8||b[4]!=0x3042)return 1;
#ifdef TEST_POSIX
    locale_t l=newlocale(LC_ALL_MASK,"C.UTF-8",(locale_t)0);
    if(!l||wcsftime_l(b,32,L"%8Y",t,l)!=8)return 2;
    freelocale(l);
#endif
    return 0;
}

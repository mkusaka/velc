#include <inttypes.h>
#include <wchar.h>
#include <errno.h>

int main(void){
    const wchar_t *s=L"\x2003 -0xA!";
    wchar_t *end=0;
    long (*const a)(const wchar_t *,wchar_t **,int)=wcstol;
    long long (*const b)(const wchar_t *,wchar_t **,int)=wcstoll;
    intmax_t (*const c)(const wchar_t *,wchar_t **,int)=wcstoimax;
    unsigned long (*const d)(const wchar_t *,wchar_t **,int)=wcstoul;
    unsigned long long (*const e)(const wchar_t *,wchar_t **,int)=wcstoull;
    uintmax_t (*const f)(const wchar_t *,wchar_t **,int)=wcstoumax;
    errno=91;
    return a(s,&end,0)!=-10||end!=s+6||b(s,0,0)!=-10||c(s,0,0)!=-10||
           d(s,0,0)!=(unsigned long)-10||e(s,0,0)!=(unsigned long long)-10||
           f(s,0,0)!=(uintmax_t)-10||errno!=91;
}

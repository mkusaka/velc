#ifndef _GNU_SOURCE
#define _GNU_SOURCE 1
#endif
#include <stdlib.h>
#include <locale.h>
#include <errno.h>
#include <float.h>
int main(void) {
    typedef long double (*P)(const char*, char **);
    typedef long double (*Q)(const char*, char **, locale_t);
    P f=&strtold;
    Q g=&strtold_l;
    locale_t utf=newlocale(LC_ALL_MASK,"C.UTF-8",(locale_t)0);
    const char *s="0x1.0000000000000002p0!";
    char *end=0;
    if(!utf || LDBL_MANT_DIG!=64)return 1;
    errno=91;
    const long double x=f(s,&end);
    if(x==1.0L || *end!='!' || errno!=91)return 2;
    const long double y=g(s,&end,utf);
    if(x!=y || *end!='!' || errno!=91)return 3;
    freelocale(utf);
    return 0;
}

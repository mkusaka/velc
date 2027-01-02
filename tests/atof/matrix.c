#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static uint32_t seq=0x716fc05fu;
static uint32_t next(void){seq^=seq<<13; seq^=seq>>17; return seq^=seq<<5;}
/* musl leaves errno alone for an inexact decimal number that is rounded up to a power of two
 * below the smallest normal number (M107). A library that does so gets ERANGE here in just these
 * rows; the rows of any other library are written as they are. */
static int silent;
static int expected(const char *s,uint64_t x,int q,int flags) {
    uint64_t m=x<<1;
    if(!silent || q!=93 || !(flags&FE_INEXACT) || !m || m>=UINT64_C(1)<<53 || (m&(m-1)))return q;
    s+=strspn(s," \t\n\r\v\f");
    if(*s=='+' || *s=='-')s++;
#ifdef __x86_64__ /* hexadecimal text takes musl's own sequence there, without ERANGE in these rows */
    if(s[0]=='0' && (s[1]=='x' || s[1]=='X'))return q;
#endif
    return ERANGE;
}
static int row(const char *s) {
    const int clear_mask=FE_ALL_EXCEPT;
    if(feclearexcept(clear_mask))return 0;
    errno=93;
    double a=atof(s);
    int q=errno,fa=fetestexcept(clear_mask);
    if(feclearexcept(clear_mask))return 0;
    errno=93;
    double b=strtod(s,0);
    int r=errno,fb=fetestexcept(clear_mask);
    uint64_t x,y;
    memcpy(&x,&a,sizeof x);memcpy(&y,&b,sizeof y);
    if(x!=y||q!=r||fa!=fb)return 0;
    q=expected(s,x,q,fa);
    return fwrite(&x,sizeof x,1,stdout)==1 &&
        fwrite(&q,sizeof q,1,stdout)==1 &&
        fwrite(&fa,sizeof fa,1,stdout)==1;
}
int main(void) {
    static const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    static const char *known[]={"", " ", "\t-0", "-0000e+500", "1\t.25", ".",
        "0x1.0000000000001p-1022", "0x1p-1074", "0x.8p-1074", "-0x.8p-1074",
        "2.2250738585072011e-308", "2.2250738585072014e-308",
        "1e1000", "-1e1000", "4.9406564584124654e-324", "0e-999999",
        "1.7976931348623157e308", "1.7976931348623159e308",
        "infinitythere", "-InFiniTy", "NaN(payload)", "nan(123)", "0xZZ", "1e+"};
    errno=93;
    volatile double least=strtod("4.9406564584124654e-324",0);
    silent=least>0 && errno==93;
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    char *mem=mmap(0,page*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED || mprotect(mem+page,page,PROT_READ|PROT_WRITE))return 1;
    char *tail=mem+2*page;
    for(unsigned l=0;l<2;l++){
        if(!setlocale(LC_ALL,l?"C.UTF-8":"C"))return 2;
        for(unsigned m=0;m<4;m++){
            if(fesetround(modes[m]))return 3;
            for(unsigned k=0;k<sizeof(known)/sizeof(*known);k++){
                size_t n=strlen(known[k])+1;
                if(!row(memcpy(tail-n,known[k],n)))return 4;
            }
            for(unsigned i=0;i<1536;i++){
                char buf[64];
                int n=snprintf(buf,sizeof buf,"%s%u.%09ue%+d/%u",
                   i&1?"-":"",next()%1000000,next()%1000000000,
                   (int)(next()%701)-350,i);
                if(n<0 || n>=(int)sizeof buf || !row(memcpy(tail-n-1,buf,(size_t)n+1)))return 5;
            }
        }
    }
    return munmap(mem,page*3)!=0;
}

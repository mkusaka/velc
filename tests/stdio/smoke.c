#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include <limits.h>
#include <unistd.h>

static int custom_vsnprintf(char *d, size_t n, const char *fmt, ...) {
    va_list a; va_start(a, fmt);
    int r=vsnprintf(d,n,fmt,a);
    va_end(a);
    return r;
}
static int custom_vfprintf(FILE *f, const char *fmt, ...) {
    va_list a; va_start(a, fmt);
    int r=vfprintf(f,fmt,a);
    va_end(a);
    return r;
}
static int custom_vprintf(const char *fmt, ...) {
    va_list a; va_start(a, fmt);
    int r=vprintf(fmt,a);
    va_end(a);
    return r;
}
static int emit(unsigned char *b, size_t n, int rc) {
    if (printf("%d:",rc)<0) return 0;
    if (fwrite(b,1,n,stdout)!=n) return 0;
    return puts("")==0;
}
#define CASE(...) do { \
    for(size_t cap=0;cap<=sizeof(buf);cap++) { \
        for(size_t k=0;k<sizeof(buf);k++) buf[k]=0xcc; \
        int rc=snprintf((char *)buf,cap,__VA_ARGS__); \
        if (!emit(buf,sizeof(buf),rc)) return 70; \
        for(size_t k=0;k<sizeof(buf);k++) buf[k]=0xcc; \
        rc=custom_vsnprintf((char *)buf,cap,__VA_ARGS__); \
        if (!emit(buf,sizeof(buf),rc)) return 71; \
    } \
} while (0)
static long sys6(long n,long a,long b,long c,long d,long e,long f){
    register long r10 __asm__("r10")=d;
    register long r8 __asm__("r8")=e;
    register long r9 __asm__("r9")=f;
    long ret;
    __asm__ volatile("syscall":"=a"(ret):"a"(n),"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");
    return ret;
}
int main(int argc, char **argv) {
    (void)argv;
    unsigned char buf[48];
    if(argc>1){
        /* These features graduated from rejection to supported, verified paths.
         * Exercise genuine success plus a still-refused mixed-position format. */
        int n=123;
        const char *x="abc%n";
        if(snprintf((char*)buf,sizeof(buf),x,&n)!=3 || n!=3 || strcmp((char*)buf,"abc")) return 90;
        const char *f="%Lf";
        if(snprintf((char*)buf,sizeof(buf),f,1.0L)!=8 || strcmp((char*)buf,"1.000000")) return 91;
        const char *p="%2$d:%1$d";
        if(snprintf((char*)buf,sizeof(buf),p,7,9)!=3 || strcmp((char*)buf,"9:7")) return 92;
        const char *mixed="%1$d/%d";
        errno=0;
        if(snprintf((char*)buf,sizeof(buf),mixed,1,2)!=-1 || errno!=EINVAL) return 101;
        const char *w="%*d";
        errno=0;
        if(snprintf(0,0,w,INT_MIN,1)!=-1 || errno!=EOVERFLOW) return 93;
        const char *wide="%2147483647d";
        if(snprintf(0,0,wide,1)!=INT_MAX) return 94;
        const char *overflow="%2147483647d+";
        errno=0;
        if(snprintf(0,0,overflow,1)!=-1 || errno!=EOVERFLOW) return 95;
        errno=0;
        if(fwrite(buf,SIZE_MAX,2,stdout)!=0 || errno!=EOVERFLOW) return 96;
        struct raw_va { unsigned gp,fp; void *overflow,*saved; } raw={47,304,0,0};
        va_list fabricated;
        _Static_assert(sizeof(fabricated)==sizeof(raw),"SysV AMD64 va_list");
        memcpy(&fabricated,&raw,sizeof(raw));
        errno=0;
        if(vsnprintf((char*)buf,sizeof(buf),"%d",fabricated)!=-1 || errno!=EINVAL) return 97;

        return 0;
    }
    CASE("hello world");
    CASE("%s-%10.4s-%-9.*s","abc","testing",3,"partial");
    CASE("[%c] %s %d %u %x %o %ld %lu %lld %llu %p %zu %td %jd",0,"a",INT_MIN,UINT_MAX,127U,911U,LONG_MIN,ULONG_MAX,LLONG_MIN,ULLONG_MAX,(void *)(uintptr_t)0x1234,SIZE_MAX,PTRDIFF_MIN,INTMAX_MIN);
    CASE("%2c %-7c %+d % d %+08d %-8d %.0d %+.0d",2,255,-1,1,123,45,0,0);
    CASE("%.0u %#.0x %#.0X %#.0o %#o %#8o %#08x",0U,0U,0U,0U,9U,9U,255U);
    CASE("%hhd %hhu %hd %hu %jd %ju %zd %zu %td %tu",255,255,65535,65535,INTMAX_MIN,UINTMAX_MAX,(ptrdiff_t)-23,(size_t)23,PTRDIFF_MIN,(size_t)SIZE_MAX);
    CASE("%*.*d-%*.*s-%%",-12,7,113,10,-4,"abcdef");
    CASE("%p %-24p %024p %.19p",(void*)0,(void *)(uintptr_t)1,(void *)(uintptr_t)1,(void *)0);
    CASE("%*d %.*x %*.*o",0,17,-1,7U,9,4,15U);
    for(unsigned i=0;i<256;i++) CASE("%#hhx/%#hho/%hhu/%+hhd",i,i,i,(int)i);
    long mapped=sys6(9,0,8192,3,0x22,-1,0);
    if (mapped<0) return 73;
    if(sys6(10,mapped+4096,4096,0,0,0,0)!=0) return 74;
    char *guard=(char *)(uintptr_t)mapped+4093;
    guard[0]='x';guard[1]='y';guard[2]='z';
    CASE("%.3s",guard);
    CASE("%.0s",guard+3);
    if(sys6(11,mapped,8192,0,0,0,0)!=0) return 75;
    if(fileno(stdin)!=0 || fileno(stdout)!=1 || fileno(stderr)!=2) return 76;
    if(fprintf(stderr,"%d %s\n",17,"err")!=7 || custom_vfprintf(stderr,"%s [%#x]\n","ok",12U)!=9 || custom_vprintf("%d\n",78)!=3) return 77;
    if(fwrite("abcdef",2,3,stdout)!=3 || fflush(stdout)!=0 || ferror(stdout)) return 78;
    if(close(1)!=0) return 79;
    static const char block[4096]={1};
    if(fwrite(block,1,sizeof(block),stdout)!=0||!ferror(stdout)) return 80;
    clearerr(stdout);
    if(ferror(stdout)) return 81;
    return 0;
}

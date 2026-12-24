#include <stddef.h>
#include <stdint.h>
#include <limits.h>
#include <errno.h>
#include <inttypes.h>
#include <stdlib.h>
#include <unistd.h>
_Static_assert(sizeof(long)==8 && sizeof(int)==4,"Linux LP64");
extern long __strtol_internal(const char *,char **,int);
extern long long __strtoll_internal(const char *,char **,int);
extern unsigned long __strtoul_internal(const char *,char **,int);
extern unsigned long long __strtoull_internal(const char *,char **,int);
extern intmax_t __strtoimax_internal(const char *,char **,int);
extern uintmax_t __strtoumax_internal(const char *,char **,int);

static long kernel(long no,long a,long b,long c,long d,long e,long f) {
    register long r10 __asm__("r10") = d, r8 __asm__("r8") = e, r9 __asm__("r9") = f;
    __asm__ volatile("syscall" : "+a"(no) : "D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9) : "rcx","r11","memory");
    return no;
}
static uint64_t digest[2]={UINT64_C(0xcbf29ce484222325),UINT64_C(0x4694d2458aee3ca9)};
static unsigned long count;
static uint64_t records[3072];
static unsigned used;
static void finish_records(void) {
    size_t n=used*sizeof(records[0]);const char *p=(const char*)records;
    while(n) {
        ssize_t z=write(1,p,n);
        if(z<=0) _exit(8);
        p+=z;n-=(size_t)z;
    }
    used=0;
}
static void hash(uint64_t v) {
    digest[0]=(digest[0]^v)*UINT64_C(0x100000001b3);
    digest[1]=(digest[1]+v)*UINT64_C(0x9e3779b185ebca87); digest[1]^=digest[1]>>17;
}
static void word(uint64_t v,ptrdiff_t end,int err) {
    hash(v); hash((uint64_t)end); hash((uint64_t)err); count++;
    records[used++]=v; records[used++]=(uint64_t)end; records[used++]=(uint64_t)err;
    if(used==sizeof(records)/sizeof(records[0]))finish_records();
}
#define CHECK(f) do {             \
    char *e=NULL; errno=137;       \
    uint64_t v=(uint64_t)f(s,&e,b); \
    if (!e) return 5;             \
    word(v,e-s,errno);             \
    errno=199; v=(uint64_t)f(s,NULL,b); \
    word(v,-1,errno);             \
} while(0)
static int strto_case(const char *s,int b) {
    CHECK(strtol); CHECK(strtoll); CHECK(strtoimax); CHECK(strtoul); CHECK(strtoull); CHECK(strtoumax);
    CHECK(__strtol_internal); CHECK(__strtoll_internal); CHECK(__strtoimax_internal);
    CHECK(__strtoul_internal); CHECK(__strtoull_internal); CHECK(__strtoumax_internal);
    return 0;
}
static void ato_case(const char *s) {
    errno=137; int i=atoi(s); word((uint64_t)i, -1,errno);
    errno=138; long l=atol(s); word((uint64_t)l, -1,errno);
    errno=139; long long ll=atoll(s); word((uint64_t)ll, -1,errno);
}
static int length(const char *s) { int n=0; while(s[n])++n; return n; }
static uint32_t rnd=0x7b3e4910;
static uint32_t random32(void) {rnd^=rnd<<13;rnd^=rnd>>17;rnd^=rnd<<5;return rnd;}
static unsigned long repr(char *out,unsigned long v,unsigned b) {
    char reverse[80]; unsigned long n=0;
    do { reverse[n++]="0123456789abcdefghijklmnopqrstuvwxyz"[v%b]; v/=b; } while(v);
    for(unsigned long i=0;i<n;i++) out[i]=reverse[n-1-i];
    return n;
}
int main(void) {
    enum {p=4096};
    long m=kernel(9,0,p*3,0,0x22,-1,0);
    if (m<0 || kernel(10,m+p,p,3,0,0,0)) return 2;
    char *lo=(char*)(m+p),*hi=lo+p;
    static const char *fixtures[]={""," ","\t\n\r\v\f","+", "-", "0", "-0", "+0", "09", "010", "08garbage",
        "0x", "0X", "0xx", "0Xg", "0x0", "0Xf","-0x", " +0xEf", "-0xf", "+0b101", " \xff", "💡",
        "  \t+-1", "\t   1", "z", "Z", "  100_", "+18446744073709551615", "-18446744073709551615",
        "18446744073709551616","-18446744073709551616","9223372036854775807",
        "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
        "0000000000000000000000000000","00018446744073709551616","0xffffffffffffffff",
        "-0x10000000000000000","+0xfffffffffffffffffffffffffffffff", "3777777777777777777777777777"};
    for (unsigned i=0;i<sizeof(fixtures)/sizeof(*fixtures);i++) {
        unsigned n=(unsigned)length(fixtures[i]);
        for(char *s=lo;;s=hi-n-1) {
            for(unsigned j=0;j<=n;j++)s[j]=fixtures[i][j];
            for(int b=-3;b<=40;b++) if(strto_case(s,b))return 5;
            if(s!=lo)break;
        }
    }
    for (unsigned b=2;b<=36;b++) {
        for(unsigned k=0;k<8;k++) {
            unsigned long v=(unsigned long[]){0,1,2147483646,2147483647,
                2147483648,UINT64_C(9223372036854775807),UINT64_C(9223372036854775808),ULONG_MAX}[k];
            for(unsigned extra=0;extra<3;extra++) for(unsigned neg=0;neg<2;neg++) {
                char local[80]={' ','\t',neg?'-':'+'}; unsigned n=3;
                n+=(unsigned)repr(local+n,v,b);
                if(extra!=0)local[n++]=extra==1?'1':'#';
                char *s=hi-n-1;
                for(unsigned j=0;j<n;j++)s[j]=local[j];
                s[n]=0;
                if(strto_case(s,(int)b))return 5;
            }
        }
    }
    for(unsigned i=0;i<12000;i++) {
        unsigned n=random32()%130;
        char *s=(i&1)?hi-n-1:lo;
        unsigned base=random32()%38;
        for(unsigned j=0;j<n;j++) {
            unsigned idx=random32()%70;
            s[j]=(i&4)?"01234567890123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-+"[idx]:(char)(1+random32()%255);
            if(i&2) s[j]=(char)('0'+random32()%10);
        }
        s[n]=0;
        if(strto_case(s,(int)base))return 5;
    }
    for(unsigned i=0;i<4096;i++) {lo[i]='9';} hi[-1]=0;
    for (int b=0;b<=36;b++) if(strto_case(lo,b))return 5;
    static const char *ato[]={"","-", " \t 1!","-2147483648","2147483647","2147483646",
        " -0000000000000000001", "    \xff", "-0x01"};
    for(unsigned i=0;i<sizeof(ato)/sizeof(*ato);i++) {
        unsigned n=(unsigned)length(ato[i]);char *s=hi-n-1;
        for(unsigned j=0;j<=n;j++)s[j]=ato[i][j];
        ato_case(s);
    }
    for(unsigned i=0;i<2000;i++) {
        char local[80]={' ','\v','\n',(i&1)?'-':'+'};
        unsigned n=4+(unsigned)repr(local+4,random32()%2147483647,10);
        local[n++]='x';local[n]=0;
        char *s=hi-n-1;
        for(unsigned j=0;j<=n;j++)s[j]=local[j];
        ato_case(s);
    }
    const char *bigs[]={"-9223372036854775808","9223372036854775807","9223372036854775806"};
    for(unsigned i=0;i<3;i++) {
        errno=137; long l=atol(bigs[i]); word((uint64_t)l,-1,errno);
        errno=139; long long ll=atoll(bigs[i]); word((uint64_t)ll,-1,errno);
    }
    finish_records();
    uint64_t result[]={count,digest[0],digest[1]};
    return write(1,(char *)result,sizeof(result))==(ssize_t)sizeof(result)?0:7;
}

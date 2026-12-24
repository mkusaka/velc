#define _GNU_SOURCE 1
#include <errno.h>
#include <inttypes.h>
#include <stdalign.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <wchar.h>

_Static_assert(sizeof(wchar_t)==4 && sizeof(time_t)==8 && sizeof(long)==8,"Linux x86-64 ABI");
static alignas(64) wchar_t h[32769];
static wchar_t *(*volatile find_word)(const wchar_t *,const wchar_t *)=wcsstr;
struct shape {size_t n; unsigned loops; size_t index; int multi;};
static const struct shape shapes[]={
    {15,300000,3,0},
    {32768,8192,1,0},
    {32768,1024,SIZE_MAX,0},
    {512,10000,400,1},
    {512,10000,SIZE_MAX,1}
};
static const wchar_t single[]=L"b";
static const wchar_t multi[]=L"bcb";
static uint64_t stamp(clockid_t id)
{
    struct timespec t;
    if(clock_gettime(id,&t)!=0)exit(5);
    return ((uint64_t)t.tv_sec)*UINT64_C(1000000000)+(uint64_t)t.tv_nsec;
}
int main(int argc,char **argv)
{
    if(argc!=2 || argv[1][0]<'0' || argv[1][0]>'4' || argv[1][1])return 2;
    const struct shape s=shapes[(unsigned)(argv[1][0]-'0')];
    for(size_t i=0;i<s.n;++i)h[i]=L'a';
    if(s.index!=SIZE_MAX){
        h[s.index]=L'b';
        if(s.multi){h[s.index+1]=L'c';h[s.index+2]=L'b';}
    }
    h[s.n]=0;
    // Runtime-selected ordinary-readable pages are pre-touched before timing.
    unsigned touched=0;
    const volatile wchar_t *v=h;
    for(size_t i=0;i<=s.n;i+=256)touched+=(unsigned)v[i];
    const wchar_t *needle=s.multi?multi:single;
    const wchar_t *expected=s.index!=SIZE_MAX?h+s.index:NULL;
    if(find_word(h,needle)!=expected)return 3;
    uint64_t acc=0,wall0=stamp(CLOCK_MONOTONIC),cpu0=stamp(CLOCK_THREAD_CPUTIME_ID);
    for(unsigned i=0;i<s.loops;++i){
        const wchar_t *q=find_word(h,needle);
        if(q!=expected)return 4;
        acc+=(uint64_t)(q?q-h+1:0);
    }
    const uint64_t cpu=stamp(CLOCK_THREAD_CPUTIME_ID)-cpu0;
    const uint64_t wall=stamp(CLOCK_MONOTONIC)-wall0;
    printf("%u %" PRIu64 " %" PRIu64 " %" PRIu64 " %u\n",s.loops,wall,cpu,acc,touched);
    return 0;
}

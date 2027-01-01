#define _GNU_SOURCE 1
#include <assert.h>
#include <errno.h>
#include <inttypes.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

enum { LIMIT=16384 };
static char src[4*LIMIT+1], dst[4*LIMIT+1];
static wchar_t wide[LIMIT+1], out[LIMIT+1];
static const char *const forms[]={"A","\xc3\xa9","\xe7\x8c\xab","\xf0\x9f\x99\x82"};
static const wchar_t words[]={0x41,0xe9,0x732b,0x1f642};
static const size_t lengths[]={16,64,384,4096,LIMIT};
static const char *const mixes[]={"ascii","utf2","utf3","utf4","ascii-2-3","ascii-2-3-4","utf2-3-4","ascii-runs","bad-lead","bad-cont"};
static const char *const apis[]={"mbstowcs","mbsrtowcs","mbsnrtowcs","wcstombs","wcsrtombs"};
static size_t (*volatile mb0)(wchar_t*,const char*,size_t)=mbstowcs;
static size_t (*volatile mb1)(wchar_t*,const char**,size_t,mbstate_t*)=mbsrtowcs;
static size_t (*volatile mb2)(wchar_t*,const char**,size_t,size_t,mbstate_t*)=mbsnrtowcs;
static size_t (*volatile wc0)(char*,const wchar_t*,size_t)=wcstombs;
static size_t (*volatile wc1)(char*,const wchar_t**,size_t,mbstate_t*)=wcsrtombs;

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;
}

static size_t prepare(size_t n,unsigned mix)
{
    size_t at=0;
    for (size_t i=0;i<n;i++) {
        unsigned k=mix;
        if (mix==4) k=i%3;
        if (mix==5) k=i%4;
        if (mix==6) k=1+i%3;
        if (mix==7) k=i%16<13 ? 0 : i%16-12;
        if (mix>=8) k=i==n/2 ? 1 : i%4;
        memcpy(src+at,forms[k],k+1);
        wide[i]=words[k];
        if (mix>=8 && i==n/2) {
            src[at+(mix==9)]=mix==8 ? (char)0xff : 'x';
            wide[i]=mix==8 ? 0xd800 : 0x110000;
        }
        at+=k+1;
    }
    src[at]=0; wide[n]=0;
    return at;
}

static inline size_t convert(unsigned api,int count,size_t n,size_t bytes)
{
    const char *p=src;
    const wchar_t *q=wide;
    mbstate_t st={0};
    wchar_t *w=count ? NULL : out;
    char *b=count ? NULL : dst;
    switch (api) {
    case 0: return mb0(w,p,count ? 0 : n+1);
    case 1: return mb1(w,&p,count ? 0 : n+1,&st);
    case 2: return mb2(w,&p,bytes+1,count ? 0 : n+1,&st);
    case 3: return wc0(b,q,count ? 0 : bytes+1);
    default: return wc1(b,&q,count ? 0 : bytes+1,&st);
    }
}

int main(int argc,char **argv)
{
    const int timed=argc==2 && !strcmp(argv[1],"time");
    for (int utf=1;utf>=0;utf--) {
    assert(setlocale(LC_CTYPE,utf ? "C.UTF-8" : "C"));
    for (unsigned api=0;api<5;api++)
        for (size_t i=0;i<sizeof lengths/sizeof *lengths;i++)
            for (unsigned mix=0;mix<(utf ? sizeof mixes/sizeof *mixes : 1);mix++) {
                size_t n=lengths[i],bytes=prepare(n,mix);
                for (int count=0;count<=1;count++) {
                    size_t want=mix>=8 ? (size_t)-1 : api<3 ? n : bytes;
                    errno=0;
                    assert(convert(api,count,n,bytes)==want);
                    if (mix>=8) assert(errno==EILSEQ);
                    else if (!count) {
                        if (api<3) assert(!wmemcmp(wide,out,n+1));
                        else assert(!memcmp(src,dst,bytes+1));
                    }
                    printf("%s/%zu/%s/%s",apis[api],n,utf ? mixes[mix] : "c-ascii",count ? "count" : "write");
                    if (timed) {
                        const unsigned reps=131072/n;
                        const uint64_t start=stamp();
                        for (unsigned r=0;r<reps;r++) assert(convert(api,count,n,bytes)==want);
                        printf(" %" PRIu64 " %u",stamp()-start,reps);
                    }
                    putchar('\n');
                }
            }
    }
}

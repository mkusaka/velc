#define _GNU_SOURCE 1
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

#define C(p) do { if(!(p)) { fprintf(stderr,"fixture line %d\n",__LINE__); exit(94); } } while(0)
/* Unsigned wchar_t has a zero minimum, which would end the string early. */
static const wchar_t alphabet[]={L'a',L'b',WCHAR_MIN ? WCHAR_MIN : 1,WCHAR_MAX};
static void expand(wchar_t *out,unsigned len,unsigned x){
    out[len]=0;
    while(len!=0){out[--len]=alphabet[x%4];x/=4;}
}
static unsigned combinations(unsigned n){return 1u<<(2*n);}
static ptrdiff_t oracle(const wchar_t *h,size_t n,const wchar_t *p,size_t m){
    if(m>n)return -1;
    for(size_t i=0;i<=n-m;++i){
        size_t j=0;
        while(j<m && h[i+j]==p[j])++j;
        if(j==m)return (ptrdiff_t)i;
    }
    return -1;
}
static uint64_t hash=UINT64_C(0xcbf29ce484222325);
static size_t count;
static void same(wchar_t *h,size_t n,wchar_t *p,size_t m){
    const ptrdiff_t expected=oracle(h,n,p,m);
    const wchar_t *result=expected<0?NULL:h+expected;
    errno=EDOM;C(wcsstr(h,p)==result&&errno==EDOM);
    errno=ERANGE;C(wcswcs(h,p)==result&&errno==ERANGE);
    ++count;hash^=(uint64_t)(expected+1);hash*=UINT64_C(1099511628211);
}
int main(void){
    const long page=sysconf(_SC_PAGESIZE);
    C(page>=1024 && page<=65536 && ((unsigned long)page%sizeof(wchar_t))==0);
    wchar_t *map=mmap(NULL,(size_t)page*4,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    C(map!=MAP_FAILED);
    size_t pagewords=(size_t)page/sizeof(wchar_t);
    C(!mprotect(map+pagewords,(size_t)page,PROT_NONE));
    C(!mprotect(map+pagewords*3,(size_t)page,PROT_NONE));
    for(unsigned n=0;n<=5;++n)
        for(unsigned m=0;m<=3;++m){
            wchar_t *h=map+pagewords-1-n,*p=map+pagewords*3-1-m;
            for(unsigned a=0;a<combinations(n);++a){
                expand(h,n,a);
                for(unsigned b=0;b<combinations(m);++b){
                    expand(p,m,b);
                    same(h,n,p,m);
                }
            }
        }
    wchar_t *h=map,*p=map+pagewords*3-2;
    for(size_t i=0;i+1<pagewords;++i)h[i]=L'a';
    h[pagewords-1]=0;p[1]=0;
    p[0]=L'b';same(h,pagewords-1,p,1);
    p[0]=L'a';same(h,pagewords-1,p,1);
    h[0]=L'z';same(h,pagewords-1,p,1);
    h[pagewords-2]=WCHAR_MAX;p[0]=WCHAR_MAX;same(h,pagewords-1,p,1);
    C(!munmap(map,(size_t)page*4));
    printf("wcsstr/wcswcs cases=%zu digest=%016" PRIx64 "\n",count,hash);
    return 0;
}

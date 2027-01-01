#define _GNU_SOURCE 1
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

static uint32_t state = UINT32_C(375041993);
static uint64_t digest = UINT64_C(1469598103934665603);
static unsigned rows;
static uint32_t next_rand(void)
{
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return state;
}

static int check(wchar_t *h, size_t n, wchar_t *p, size_t m)
{
    size_t want = n+1;
    for (size_t j=0; j+m<=n; ++j) {
        size_t i=0;
        while (i<m && h[j+i]==p[i]) ++i;
        if (i==m) { want=j; break; }
    }
    wchar_t *result=want<=n ? h+want : NULL;
    if (wcsstr(h,p)!=result || wcswcs(h,p)!=result) return 0;
    digest=(digest^want)*UINT64_C(1099511628211);
    ++rows;
    return 1;
}

int main(void)
{
    long page=sysconf(_SC_PAGESIZE);
    if (page<4096 || page%(long)sizeof(wchar_t)) return 90;
    wchar_t *end[2];
    char *maps[2];
    for (unsigned j=0; j<2; ++j) {
        maps[j]=mmap(NULL,(size_t)page*2,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
        if (maps[j]==MAP_FAILED || mprotect(maps[j],(size_t)page,PROT_READ|PROT_WRITE)) return 91;
        end[j]=(wchar_t *)(maps[j]+page);
    }
    const size_t n=1023;
    wchar_t *h=end[0]-n-1;
    for (unsigned i=0; i<512; ++i) {
        const size_t m=8+next_rand()%249;
        wchar_t *p=end[1]-m-1;
        const unsigned period=1+i%5;
        for (size_t j=0; j<n; ++j) h[j]=(wchar_t)(0x10000u+j%period);
        for (size_t j=0; j<m; ++j) p[j]=h[j];
        p[m/2]=(wchar_t)(UINT32_MAX-i);
        if (i%3==0) h[n-m+m/2]=p[m/2];
        if (i%3==1) for (size_t j=n-m; j<n; ++j) h[j]=p[j-(n-m)];
        h[n]=p[m]=0;
        if (!check(h,n,p,m)) return 92;
        for (size_t j=0; j<m; ++j) p[j]=(wchar_t)(1u+(next_rand()&255u));
        if (i%2==0) for (size_t j=0; j<m; ++j) h[i+j]=p[j];
        if (!check(h,n,p,m)) return 93;
    }
    /* Starts 0–4 spend the credit; the first resumed candidate must win. */
    const size_t m=32;
    wchar_t *p=end[1]-m-1;
    for (size_t j=0; j<n; ++j) h[j]=L'a';
    for (size_t j=0; j<m; ++j) p[j]=L'a';
    h[5+16]=h[48+16]=p[16]=L'b';
    h[n]=p[m]=0;
    if (!check(h,n,p,m)) return 96;
    for (unsigned j=0; j<2; ++j) if (munmap(maps[j],(size_t)page*2)) return 94;
    printf("PASS wide Two-Way search: %u valid guarded results and digest %016llx\n",rows,(unsigned long long)digest);
    return rows==1025 ? 0 : 95;
}

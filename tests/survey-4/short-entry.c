#define _POSIX_C_SOURCE 200809L
#include <stdint.h>
#include <stdio.h>
#include <time.h>
#include <wchar.h>

static wchar_t hay[65], needle[8];
static wchar_t *(*volatile search)(const wchar_t *,const wchar_t *)=wcsstr;

static uint64_t tick(void)
{
    struct timespec t;
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t)) return 0;
    return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;
}

int main(int argc,char **argv)
{
    for (unsigned n=8;n<=64;n*=2) for (unsigned m=1;m<=7;m++) for (unsigned hit=0;hit<2;hit++) {
        for (unsigned i=0;i<n;i++) hay[i]=(wchar_t)(L'c'+i%13);
        for (unsigned i=0;i<m;i++) needle[i]=(wchar_t)(0x3040+i);
        hay[n]=needle[m]=0;
        if (hit) for (unsigned i=0;i<m;i++) hay[n-m+i]=needle[i];
        const wchar_t *want=hit ? hay+n-m : NULL;
        if (search(hay,needle)!=want) return 2;
        if (argc==1) { printf("%u/%u/%u\n",n,m,hit); continue; }
        const unsigned reps=65536;
        unsigned good=0;
        uint64_t start=tick();
        for (unsigned i=0;i<reps;i++) good+=search(hay,needle)==want;
        uint64_t end=tick();
        if (!start || end<start || good!=reps) return 3;
        printf("%u/%u/%u %llu %u\n",n,m,hit,(unsigned long long)(end-start),reps);
    }
    (void)argv;
    return 0;
}

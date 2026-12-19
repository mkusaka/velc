#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>

/* Run only under native x86-64 default PC=64 and FE_TONEAREST.
 * The driver compares matched objects, CPU and alternating runs. */
static volatile long double sink;
static const char *const text[] = {
    "17", "808e3", "1.75", "1.23456789012345678901234567890123456789e180"
};
static uint64_t startticks(void) {
    unsigned lo,hi;
    __asm__ volatile("lfence; rdtsc":"=a"(lo),"=d"(hi)::"memory");
    return ((uint64_t)hi<<32)|lo;
}
static uint64_t stopticks(void) {
    unsigned lo,hi,cpu;
    __asm__ volatile("rdtscp; lfence":"=a"(lo),"=d"(hi),"=c"(cpu)::"memory");
    return ((uint64_t)hi<<32)|lo;
}
int main(int argc,char **argv) {
    uint16_t cw;
    __asm__ volatile("fnstcw %0":"=m"(cw)::"memory");
    if ((cw&0x0f00u)!=0x0300u) return 1;
    unsigned long n=argc>1 ? strtoul(argv[1],0,10):16000;
    if (n==0||n>1000000) return 2;
    for (unsigned j=0;j<5;j++) {
        char *end;
        wchar_t *wend;
        if (j<4) {
            const char *s=text[j];
            if (strtold(s,&end)==0 || *end) return 3;
            for (unsigned k=0;k<512;k++) sink=strtold(s,&end);
            uint64_t a=startticks();
            for (unsigned long k=0;k<n;k++) sink=strtold(s,&end);
            uint64_t z=stopticks();
            printf("%u %llu %lu\n",j,(unsigned long long)(z-a),n);
        } else {
            if (wcstold(L"17",&wend)==0 || *wend) return 4;
            for (unsigned k=0;k<512;k++) sink=wcstold(L"17",&wend);
            uint64_t a=startticks();
            for (unsigned long k=0;k<n;k++) sink=wcstold(L"17",&wend);
            uint64_t z=stopticks();
            printf("%u %llu %lu\n",j,(unsigned long long)(z-a),n);
        }
    }
    return 0;
}

#include <complex.h>
#include <stdint.h>
#include <stdio.h>
typedef union {long double value;struct {uint64_t m;uint16_t se,p0,p1,p2;} raw;} LD;
typedef union {long double complex value;LD part[2];} LC;
static LD word(uint64_t m,uint16_t se){return (LD){.raw={m,se,0,0,0}};}
int main(void){
    // All inputs are finite binary80 values; nearest rounding.
    unsigned mx=0x1f80;unsigned short cw=0x037f;
    __asm__ volatile("fninit;fldcw %0;ldmxcsr %1"::"m"(cw),"m"(mx):"memory");
    LC z={.part={word(1ull<<63,0x3fff+2000),word(0,0)}},res;
    res.value=csqrtl(z.value);
    if(res.part[0].raw.se!=0x7fff||res.part[0].raw.m!=(1ull<<63)
       ||res.part[1].raw.m!=0||res.part[1].raw.se!=0)return 2;
    puts("csqrtl finite 2^2000 + i0 yields +infinity + i0; ideal real 2^1000 is finite");
    z=(LC){.part={word(0xfa00000000000000ull,0x3fff+9),word(0,0x8000)}};
    res.value=cexpl(z.value);
    if(res.part[0].raw.se!=0x7fff||res.part[0].raw.m!=(1ull<<63)
       ||res.part[1].raw.m!=0||res.part[1].raw.se!=0x8000)return 3;
    puts("cexpl finite 1000 - i0 yields +infinity - i0; ideal real e^1000 lies below 2^1500");
    return 0;
}

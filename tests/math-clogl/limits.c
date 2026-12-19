#include <complex.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union{long double v;struct{uint64_t m;uint16_t se,p0,p1,p2;} raw;} LD;
typedef union{long double complex z;LD v[2];} Z;
int main(void){
    unsigned mx=0x1f80;unsigned short cw=0x37f;
    __asm__ volatile("fninit;fldcw %0;ldmxcsr %1"::"m"(cw),"m"(mx):"memory");
    Z input={.v={{.v=0x1p2000L},{.v=-0.0L}}}, out;
    out.z=clogl(input.z);
    if(!(1386.L<out.v[0].v && out.v[0].v<1387.L))return 1;
    if(out.v[1].raw.m || out.v[1].raw.se!=0x8000)return 2;
    puts("clogl extended range: finite real for 2^2000 - i0, signed negative-zero phase");
    input.v[0].raw.m=UINT64_MAX;input.v[0].raw.se=0x7ffe;
    input.v[1]=input.v[0];out.z=clogl(input.z);
    if(out.v[0].raw.se!=0x7fff||out.v[0].raw.m!=0x8000000000000000ull)return 3;
    if(!(0.78L<out.v[1].v && out.v[1].v<0.79L))return 4;
    puts("clogl pinned finite-input norm can overflow before the real logarithm");
}

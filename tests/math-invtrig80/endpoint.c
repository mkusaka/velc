#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union { long double value; struct { uint64_t m; uint16_t se; } raw; } LD;
int main(void) {
    unsigned short old, down;
    __asm__ volatile("fnstcw %0" : "=m"(old));
    down = (unsigned short)((old & ~0x0f00u) | 0x0700u);
    __asm__ volatile("fldcw %0" :: "m"(down) : "memory");
    LD positive = {.value=acosl(1.0L)}, zero = {.value=asinl(-0.0L)};
    __asm__ volatile("fldcw %0" :: "m"(old) : "memory");
    if (positive.raw.se!=0 || positive.raw.m!=0 || zero.raw.se!=0x8000 || zero.raw.m!=0)
        return 1;
    puts("invtrig80 endpoints: downward acos(+1) is +0; asin(-0) is -0");
    return 0;
}

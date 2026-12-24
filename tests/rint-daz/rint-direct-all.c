#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union {float f;uint32_t u;}F;
typedef union {double f;uint64_t u;}D;
int main(void){
 static double(*d[])(double)={rint,nearbyint,ceil,floor,trunc,round};
 static float(*f[])(float)={rintf,nearbyintf,ceilf,floorf,truncf,roundf};
 for(unsigned op=0;op<6;op++)
 for(unsigned w=0;w<2;w++)for(unsigned i=0;i<3;i++)for(unsigned r=0;r<4;r++)for(unsigned sign=0;sign<2;sign++)for(unsigned daz=0;daz<2;daz++)for(unsigned ftz=0;ftz<2;ftz++){
 unsigned mx=0x1f80u|(r<<13)|(daz<<6)|(ftz<<15),after;
 F x={.u=(sign<<31)|(i==0?1u:i==1?0x7fffffu:0x800000u)},y;
 D a={.u=((uint64_t)sign<<63)|(i==0?1ull:i==1?0xfffffffffffffull:0x10000000000000ull)},b;
 unsigned long long bits;
 __asm__ volatile("ldmxcsr %0"::"m"(mx):"memory");
 if(w==0){b.f=d[op](a.f);bits=b.u;}else{y.f=f[op](x.f);bits=y.u;}
 __asm__ volatile("stmxcsr %0":"=m"(after)::"memory");
 printf("%u %u %u %u %u %u %u %016llx %04x\n",op,w,i,r,sign,daz,ftz,bits,after);
 }
}

#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union {double f; uint64_t u;} D;
static double (*volatile owner[2])(double)={floor,ceil};
int main(void){
 const uint64_t sample[]={1,0x000fffffffffffffull,0x8000000000000001ull,0x800fffffffffffffull,0,0x8000000000000000ull};
 for(unsigned m=0;m<4;m++)for(unsigned t=0;t<2;t++)for(unsigned f=0;f<2;f++)for(unsigned i=0;i<6;i++){
  unsigned control=0x1fc0u|(m<<13)|(t<<15),after=0;
  D x={.u=sample[i]},z;
  __asm__ volatile("ldmxcsr %0"::"m"(control):"memory");
  z.f=owner[f](x.f);
  __asm__ volatile("stmxcsr %0":"=m"(after)::"memory");
  if(z.u!=sample[i]||after!=control){
    printf("raw DAZ passthrough: mode=%u ftz=%u op=%u input=%016llx result=%016llx mxcsr=%04x\n",m,t,f,(unsigned long long)sample[i],(unsigned long long)z.u,after);
    return 1;
  }
 }
 puts("PASS floor/ceil native raw DAZ passthrough (96 controls)");
}

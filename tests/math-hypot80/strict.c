#include <complex.h>
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef union{long double f; struct{uint64_t m;uint16_t e;} a;} L;
typedef struct{uint64_t m;uint16_t e,cw,sw,en;uint32_t mx,pad;} Row;
_Static_assert(sizeof(long double complex)==2*sizeof(L),"SysV binary80 pair");
static uint64_t rnd(uint64_t*s){uint64_t a=*s;a^=a<<13;a^=a>>7;a^=a<<17;return *s=a;}
static void random_input(L *x,uint64_t b,uint64_t q,unsigned i,unsigned char other){
    const unsigned exps[]={0,1,0x20be,0x20bf,0x3ffe,0x3fff,0x5f3f,0x5f40,0x7ffd,0x7ffe,0x7fff};
    unsigned e=(i%4==0)?exps[(q>>16)%11]:((i%4==1)?0x3fd0+q%100:((i%4==2)?0x20a0+q%90:q&0x7fff));
    if(other && (i%7==0))e=0x5f20+q%65;
    if(other && (i%7==1))e=0x7fce + q%49;
    x->a.e=(q&0x8000)|e;
    x->a.m=b|(e?UINT64_C(0x8000000000000000):0);
    if(i%83==0)x->a.m=0;
    if(i%73==0)x->a.m=UINT64_C(0x8000000000000000);
}
int main(void){
 uint64_t seed=0xefde6adcb16807b4;Row batch[1024];unsigned j=0;
#ifdef ORACLE
 (void)batch; (void)j;
#endif
 for(unsigned rc=0;rc<4;rc++)for(unsigned pc=0;pc<4;pc++)for(unsigned op=0;op<2;op++)for(unsigned i=0;i<16000;i++){
  if(pc==1)continue;
  uint64_t b=rnd(&seed),q=rnd(&seed),d=rnd(&seed),u=rnd(&seed);
  L x[2]={{0},{0}}, y={0};
  random_input(&x[0],b,q,i,0);
  random_input(&x[1],d,u,i,1);
  if(i%21==0){  // Exercise gap boundary 63, 64, 65 at widely spaced magnitudes.
   const unsigned exps[]={64,65,0x20bf,0x3f00,0x5f40,0x7ffe};
   unsigned e=exps[(q>>16)%6];
   x[0].a.e=(q&0x8000)|e;
   x[1].a.e=(u&0x8000)|(e-63-i%5%3);
  }
  if(i%41==0){ x[0].a.e=0x7fff|(q&0x8000); x[1].a.e=0x7fff|(u&0x8000); }
  if(i%47==0){ x[0].a.e=q&0x8000; x[0].a.m=q%2?0:(d>>1); x[1].a.e=u&0x8000; x[1].a.m=u%2?0:(d>>1); }
  if(i%37==0){ // Positive and negative smallest subnormal/normal, qNaN, sNaN, infinity.
   const uint64_t sig[]={0,1,UINT64_C(0x7fffffffffffffff),UINT64_C(0x8000000000000000),UINT64_C(0x8000000000000001),UINT64_C(0xc000000000000123)};
   x[i%2].a.m=sig[(q>>16)%6];
  }
  unsigned cw=0x7f|(pc<<8)|(rc<<10),mx=0x1f80|((3-rc)<<13)|(i%7==0?0x3f:0);
  _Alignas(16) unsigned state[7]={cw,i%5==0?0x3f:0,0xffff,0,0,0,0};
  unsigned short sw,outcw;unsigned outmx;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");
  errno=183;
  if(op==0)y.f=hypotl(x[0].f,x[1].f);
  else {
    long double complex z;
    memcpy(&z,x,sizeof z);
    y.f=cabsl(z);
  }
  unsigned en=errno;(void)en;
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%61==0)
   printf("%u %u %u %04x %016llx %04x %016llx %04x %016llx\n",rc,pc,op,x[0].a.e,(unsigned long long)x[0].a.m,x[1].a.e,(unsigned long long)x[1].a.m,y.a.e,(unsigned long long)y.a.m);
#else
  batch[j++]=(Row){y.a.m,y.a.e,outcw,sw&0x3f,en,outmx,0};
  if(j==1024){if(fwrite(batch,sizeof*batch,j,stdout)!=j)return 2;j=0;}
#endif
 }
 #ifndef ORACLE
 return j&&fwrite(batch,sizeof*batch,j,stdout)!=j;
 #else
 return 0;
 #endif
}

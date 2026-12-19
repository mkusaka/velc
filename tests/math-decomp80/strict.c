#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{long double f; struct{uint64_t m;uint16_t e;} a;} L;
typedef struct{uint64_t m,m2;uint16_t e,e2,cw,sw,en,pad16;uint32_t mx;int exp;} Row;
static uint64_t rnd(uint64_t*s){uint64_t a=*s;a^=a<<13;a^=a>>7;a^=a<<17;return *s=a;}
int main(void){

 uint64_t seed=0xa349c01f6352b7a5;Row batch[1024];unsigned j=0;
#ifdef ORACLE
 (void)batch; (void)j;
#endif
 for(unsigned rc=0;rc<4;rc++)for(unsigned pc=0;pc<4;pc++)for(unsigned op=0;op<2;op++)for(unsigned i=0;i<10000;i++){
  if(pc==1)continue;
  uint64_t b=rnd(&seed),q=rnd(&seed);L x={0},y={0};
  x.a.e=(q&0x8000)|((i%4==0)?0:(i%4==1)?0x7fff:(i%4==2)?0x3fd0+q%93:q&0x7fff);
  x.a.m=b|((x.a.e&0x7fff)?UINT64_C(0x8000000000000000):0);
  if(i%83==0)x.a.m=0;
  if(i%73==0)x.a.m=UINT64_C(0x8000000000000000);
  unsigned cw=0x7f|(pc<<8)|(rc<<10),mx=0x1f80|((3-rc)<<13)|(i%7==0?0x3f:0);
  _Alignas(16) unsigned state[7]={cw,i%5==0?0x3f:0,0xffff,0,0,0,0};
  unsigned short sw,outcw;unsigned outmx;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");
  errno=183;int exp=0x98765;L integer={0};
  if(op==0)y.f=frexpl(x.f,&exp);else y.f=modfl(x.f,&integer.f);
  unsigned en=errno;(void)en;
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%53==0)printf("%u %u %u %04x %016llx %04x %016llx %04x %016llx %d\n",rc,pc,op,x.a.e,(unsigned long long)x.a.m,y.a.e,(unsigned long long)y.a.m,integer.a.e,(unsigned long long)integer.a.m,exp);
#else
  batch[j++]=(Row){.m=y.a.m,.m2=integer.a.m,.e=y.a.e,.e2=integer.a.e,.cw=outcw,.sw=sw&0x3f,.en=en,.mx=outmx,.exp=exp};
  if(j==1024){if(fwrite(batch,sizeof*batch,j,stdout)!=j)return 2;j=0;}
#endif
 }
 #ifndef ORACLE
 return j&&fwrite(batch,sizeof*batch,j,stdout)!=j;
 #else
 return 0;
 #endif
}

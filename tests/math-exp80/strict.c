#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{long double f; struct{uint64_t m;uint16_t e;} a;} L;
typedef struct{uint64_t m;uint16_t e,cw,sw,en;uint32_t mx,pad;} Row;
static uint64_t rnd(uint64_t*s){uint64_t a=*s;a^=a<<13;a^=a>>7;a^=a<<17;return *s=a;}
int main(void){
 long double (*const ops[])(long double)={expl,exp2l,expm1l};
 uint64_t seed=0xa349c01f6352b7a5;Row batch[1024];unsigned j=0;
#ifdef ORACLE
 (void)batch; (void)j;
#endif
 for(unsigned rc=0;rc<4;rc++)for(unsigned pc=0;pc<4;pc++)for(unsigned op=0;op<3;op++)for(unsigned i=0;i<10000;i++){
  if(pc==1)continue;
  uint64_t b=rnd(&seed),q=rnd(&seed);L x={0},y={0};
  x.a.e=(q&0x8000)|((i%4==0)?0:(i%4==1)?0x7fff:(i%4==2)?0x3fb0+q%100:q&0x7fff);
  x.a.m=b|((x.a.e&0x7fff)?UINT64_C(0x8000000000000000):0);
  if(i%83==0)x.a.m=0;
  if(i%73==0)x.a.m=UINT64_C(0x8000000000000000);
  if(i%57==0){x.a.e=(x.a.e&0x8000)|(0x3ffe + i%3);x.a.m=0x8000000000000000ull+(i%3)*0x4000000000000000ull;}
  if(i%17==0){
    const uint16_t exps[]={0x3fbf,0x3fdf,0x400c,0x400d,0x400e};
    const uint64_t m=0x8000000000000000ull;
    x.a.e=(q&0x8000)|exps[i%5];
    if(i%3==0){x.a.e--;x.a.m=UINT64_MAX-(i%39);}
    else x.a.m=m+(i%39);
  }
  if(i%31==0){
    const long double cases[]={-16382.L,-16445.L,-16446.L,16384.L,11356.52340629414395L,-11399.49853148886056L,-45.05456673639644L,0.5L,-0.5L,1.5L,-1.5L,0.L,-0.L};
    x.f=cases[i%(sizeof cases/sizeof cases[0])];
    if(i%3==0)x.a.m++;
  }
  unsigned cw=0x7f|(pc<<8)|(rc<<10),mx=0x1f80|((3-rc)<<13)|(i%7==0?0x3f:0);
  _Alignas(16) unsigned state[7]={cw,i%5==0?0x3f:0,0xffff,0,0,0,0};
  unsigned short sw,outcw;unsigned outmx;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");
  errno=183;uint64_t m;uint16_t e=0;
  y.f=ops[op](x.f);m=y.a.m;e=y.a.e;
  unsigned en=errno;(void)en;
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%53==0)printf("%u %u %u %04x %016llx %04x %016llx\n",rc,pc,op,x.a.e,(unsigned long long)x.a.m,e,(unsigned long long)m);
#else
  batch[j++]=(Row){m,e,outcw,sw&0x3f,en,outmx,0};
  if(j==1024){if(fwrite(batch,sizeof*batch,j,stdout)!=j)return 2;j=0;}
#endif
 }
 #ifndef ORACLE
 return j&&fwrite(batch,sizeof*batch,j,stdout)!=j;
 #else
 return 0;
 #endif
}

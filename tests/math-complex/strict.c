#define _GNU_SOURCE
#include <complex.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{float complex z;float f[2];uint32_t u[2];} F;
typedef union{double complex z;double f[2];uint64_t u[2];} D;
typedef union{long double complex z;long double f[2];struct{uint64_t m;uint16_t se;}u[2];} L;
typedef struct{uint64_t a,b;uint32_t mx;uint16_t ae,be,sw,en;uint32_t pad;} Row;
static uint64_t rng(uint64_t *s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static uint64_t sample(uint64_t a,unsigned i,unsigned n){
  uint64_t s=UINT64_C(1)<<(n-1),frac=n==32?0x7fffff:UINT64_C(0xfffffffffffff);
  uint64_t inf=(s-1)&~frac; if(n==32)a&=UINT32_MAX;
  if(i%9==0)return a&s;
  if(i%9==1)return (a&s)|inf;
  if(i%9==2)return (a&s)|inf|(a&frac)|1;
  if(i%9==3)return (a&s)|(a&frac)|1;
  if(i%9==4)return (a&s)|frac;
  return a;
}
static Row one(unsigned width,unsigned op,uint64_t a,uint64_t b,uint16_t ea,uint16_t eb,unsigned mx,unsigned cw,unsigned sw){
 _Alignas(16) unsigned state[7]={cw,sw,0xffff,0,0,0,0}; Row r={0};
 __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(state),"m"(mx):"memory");errno=183;
 if(width==0){F x={.u={(uint32_t)a,(uint32_t)b}}, y={0};
  if(op==0)y.f[0]=crealf(x.z);else if(op==1)y.f[0]=cimagf(x.z);else if(op==2)y.z=conjf(x.z);
  else if(op==3)y.z=cprojf(x.z);else if(op==4)y.f[0]=cabsf(x.z);else y.f[0]=cargf(x.z);
  r.a=y.u[0];r.b=y.u[1];
 }else if(width==1){D x={.u={a,b}},y={0};
  if(op==0)y.f[0]=creal(x.z);else if(op==1)y.f[0]=cimag(x.z);else if(op==2)y.z=conj(x.z);
  else if(op==3)y.z=cproj(x.z);else if(op==4)y.f[0]=cabs(x.z);else y.f[0]=carg(x.z);
  r.a=y.u[0];r.b=y.u[1];
 }else{L x={.u={{a,ea},{b,eb}}},y={0};
  if(op==0)y.f[0]=creall(x.z);else if(op==1)y.f[0]=cimagl(x.z);else if(op==2)y.z=conjl(x.z);else y.z=cprojl(x.z);
  r.a=y.u[0].m;r.b=y.u[1].m;r.ae=y.u[0].se;r.be=y.u[1].se;
 }
 r.en=errno; __asm__ volatile("fnstsw %0;stmxcsr %1":"=m"(r.sw),"=m"(r.mx)::"memory");r.sw&=63;
 return r;
}
int main(void){
 uint64_t seed=0x2a5832907104a2e1;
#ifndef ORACLE
 Row batch[1024];unsigned j=0;
#endif

 for(unsigned mode=0;mode<4;mode++)for(unsigned ft=0;ft<4;ft++)for(unsigned w=0;w<3;w++)for(unsigned op=0;op<(w==2?4u:6u);op++)for(unsigned i=0;i<8000;i++){
  uint64_t a=rng(&seed),b=rng(&seed);uint16_t ea=(uint16_t)rng(&seed),eb=(uint16_t)rng(&seed);
  if(w<2){a=sample(a,i,w?64:32);b=sample(b,i/9,w?64:32);}
  else{if(i%9==0){a=0;ea&=0x8000;}if(i%9==1){a=UINT64_C(1)<<63;ea|=0x7fff;}if(i%9==2){ea|=0x7fff;}if(i%9==3){ea&=0x8000;}if(i%9==4){b=UINT64_C(1)<<63;eb|=0x7fff;}}
  unsigned mx=0x1f80|(mode<<13)|((ft&1)<<6)|((ft&2)<<14)|(i%3==0?0x3f:0);
  unsigned cw=0x37f|((3-mode)<<10),sw=i%7==0?0x3f:0;
#ifdef ORACLE
  if(op<4 && i%43==0){Row r=one(w,op,a,b,ea,eb,mx,cw,sw);printf("%u %u %016llx %016llx %04x %04x %016llx %016llx %04x %04x\n",w,op,(unsigned long long)a,(unsigned long long)b,ea,eb,(unsigned long long)r.a,(unsigned long long)r.b,r.ae,r.be);}
#else
  batch[j++]=one(w,op,a,b,ea,eb,mx,cw,sw);if(j==1024){if(fwrite(batch,sizeof*batch,j,stdout)!=j)return 2;j=0;}
#endif
 }
#ifndef ORACLE
 return j&&fwrite(batch,sizeof*batch,j,stdout)!=j;
#else
 return 0;
#endif
}

#define _GNU_SOURCE
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union{double f;uint64_t u;} F64;
typedef union{float f;uint32_t u;} F32;
typedef struct{uint64_t y;uint32_t mx;uint16_t sw,cw,en,zero;uint32_t pad;} Row;
_Static_assert(sizeof(Row)==24,"padding-free records");
static uint64_t next(uint64_t *s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0xa3c40cf9b0815d15; Row buf[1024]; unsigned k=0;
#ifdef ORACLE
 (void)buf;(void)k;
#endif
 const double edge64[]={0.,0x1p-54,0x1p-1022,1./256,1./128,1.,2.,512.,928.,1022.,1023.,1024.,1074.,1075.,INFINITY};
 const float edge32[]={0.,0x1p-126f,1.f/128,1.f/64,1.f/32,1.,2.,126.,127.,128.,149.,150.,INFINITY};
 for(unsigned mode=0;mode<4;mode++)for(unsigned width=0;width<2;width++)for(unsigned i=0;i<190000;i++){
   uint64_t r=next(&seed),j=next(&seed),bx,out;
   unsigned cw=0x37f|((3-mode)<<10),mx=0x1f80|(mode<<13)|(i%11==0?0x3f:0);
#ifndef ORACLE
   if(i%47==0)mx|=0x8000;
   if(i%53==0)mx|=0x0040;
#endif
   _Alignas(16) unsigned state[7]={cw,i%7==0?0x3f:0,0xffff,0,0,0,0};
   unsigned short sw,outcw;unsigned outmx;
   if(width==0){
     F64 x={.u=r},y;
     if(i%3==0){
       unsigned z=(i/3)%(sizeof edge64/sizeof*edge64);
       x.f=edge64[z];
       x.u=(r&0x8000000000000000ull)|((x.u+(j%513)-256)&0x7fffffffffffffffull);
     } else if(i%5==0){
       x.f=(double)((int32_t)(r%275201)-137600)*0x1p-7+0x1p-8;
       x.u+=(j%5)-2;
     }
     bx=x.u;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     y.f=exp2(x.f);
     out=y.u;
   } else {
     F32 x={.u=(uint32_t)r},y;
     if(i%3==0){
       unsigned z=(i/3)%(sizeof edge32/sizeof*edge32);
       x.f=edge32[z];
       x.u=((uint32_t)r&0x80000000u)|((x.u+(uint32_t)(j%513)-256)&0x7fffffffu);
     } else if(i%5==0){
       x.f=(float)((int32_t)(r%9601)-4800)*0x1p-5f+0x1p-6f;
       x.u+=(uint32_t)(j%5)-2;
     }
     bx=x.u;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     y.f=exp2f(x.f);
     out=y.u;
   }
   __asm__ volatile("fnstsw %0; fnstcw %1; stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
   if(i%37==0)printf("%u %u %016llx %016llx\n",width,mode,(unsigned long long)bx,(unsigned long long)out);
#else
   (void)bx;
   buf[k++]=(Row){out,outmx,(uint16_t)(sw&0x3f),outcw,(uint16_t)errno,0,0};
   if(k==1024){if(fwrite(buf,sizeof*buf,k,stdout)!=k)return 2;k=0;}
#endif
 }
#ifdef ORACLE
 return 0;
#else
 return k&&fwrite(buf,sizeof*buf,k,stdout)!=k;
#endif
}

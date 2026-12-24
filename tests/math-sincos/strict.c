#define _GNU_SOURCE
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union{double f;uint64_t u;} F64;
typedef union{float f;uint32_t u;} F32;
typedef struct{uint64_t s,c,a;uint32_t mx,amx;uint16_t sw,cw,en,asw,acw,aen;uint32_t pad;} Row;
_Static_assert(sizeof(Row)==48,"padding-free records");
static uint64_t next(uint64_t *s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0x1c039f0a0d685e87; Row buf[1024]; unsigned k=0;
#ifdef ORACLE
 (void)buf; (void)k;
#endif
 const uint64_t around64[]={0,0x000fffffffffffffull,0x0010000000000000ull,0x3e46a09e00000000ull,0x3e50000000000000ull,0x3fe921fb00000000ull,0x3fe921fb54442d18ull,0x400921fb54442d18ull,0x413921fb00000000ull,0x7fefffffffffffffull,0x7ff0000000000000ull,0x7ff8000000000000ull,0x7fffffffffffffffull};
 const uint32_t around32[]={0,0x000fffff,0x00100000,0x007fffff,0x00800000,0x39800000,0x3f490fda,0x4016cbe3,0x407b53d1,0x40afeddf,0x40e231d5,0x4dc90fdb,0x7f7fffff,0x7f800000,0x7fc00000,0x7fffffff};
 for(unsigned mode=0;mode<4;mode++)for(unsigned width=0;width<2;width++)for(unsigned i=0;i<200000;i++){
   uint64_t r=next(&seed),j=next(&seed),bx,s,c,a;
   unsigned cw=0x37f|((3-mode)<<10), mx=0x1f80|(mode<<13)|(i%11==0?0x3f:0);
   // Exercise FTZ and DAZ independently in the all-input parity gate.
#ifndef ORACLE
   if(i%47==0)mx|=0x8000;
   if(i%53==0)mx|=0x0040;
#endif
   _Alignas(16) unsigned state[7]={cw,i%7==0?0x3f:0,0xffff,0,0,0,0};
   unsigned short sw,outcw,asw,acw;unsigned outmx,amx,en,aen;
   if(width==0){
     F64 x={.u=r},ss,cc,aa;
     if(i%3==0){
       unsigned z=(i/3)%(sizeof around64/sizeof*around64);
       x.u=(r&0x8000000000000000ull)|((around64[z]+(j%257)-128)&0x7fffffffffffffffull);
     } else if(i%5==0){x.u=(r&0x800fffffffffffffull)|((0x3e0ull+j%80)<<52);}
     bx=x.u;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     sincos(x.f,&ss.f,&cc.f);
     __asm__ volatile("fnstsw %0; fnstcw %1; stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
     en=(unsigned)errno;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     sincos(x.f,&aa.f,&aa.f);
     __asm__ volatile("fnstsw %0; fnstcw %1; stmxcsr %2":"=m"(asw),"=m"(acw),"=m"(amx)::"memory");
     aen=(unsigned)errno;
     s=ss.u;c=cc.u;a=aa.u;
   } else {
     F32 x={.u=(uint32_t)r},ss,cc,aa;
     if(i%3==0){
       unsigned z=(i/3)%(sizeof around32/sizeof*around32);
       x.u=((uint32_t)r&0x80000000u)|((around32[z]+(uint32_t)(j%257)-128)&0x7fffffffu);
     } else if(i%5==0){x.u=((uint32_t)r&0x807fffffu)|((0x60u+(uint32_t)(j%70))<<23);}
     bx=x.u;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     sincosf(x.f,&ss.f,&cc.f);
     __asm__ volatile("fnstsw %0; fnstcw %1; stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
     en=(unsigned)errno;
     __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
     errno=183;
     sincosf(x.f,&aa.f,&aa.f);
     __asm__ volatile("fnstsw %0; fnstcw %1; stmxcsr %2":"=m"(asw),"=m"(acw),"=m"(amx)::"memory");
     aen=(unsigned)errno;
     s=ss.u;c=cc.u;a=aa.u;
   }
#ifdef ORACLE
   (void)a;(void)en;(void)aen;
   if(i%59==0)printf("%u %u %016llx %016llx %016llx\n",width,mode,(unsigned long long)bx,(unsigned long long)s,(unsigned long long)c);
#else
   (void)bx;
   buf[k++]=(Row){s,c,a,outmx,amx,(uint16_t)(sw&0x3f),outcw,(uint16_t)en,(uint16_t)(asw&0x3f),acw,(uint16_t)aen,0};
   if(k==1024){if(fwrite(buf,sizeof*buf,k,stdout)!=k)return 2;k=0;}
#endif
 }
#ifdef ORACLE
 return 0;
#else
 return k&&fwrite(buf,sizeof*buf,k,stdout)!=k;
#endif
}

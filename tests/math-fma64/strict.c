#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{double f;uint64_t u;} F;
typedef struct{uint64_t y;uint32_t mx;uint16_t cw,sw,en,pad;uint32_t pad2;} Row;
static uint64_t nxt(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0x2b6ead70d5820a43;
 const uint64_t edge[]={0,1,2,0xfffffffffffffull,0x10000000000000ull,0x3ff0000000000000ull,0x7fefffffffffffffull,0x7ff0000000000000ull,0x7ff0000000000001ull,0x7ff7ffffffffffffull,0x7ff8000000000000ull};
 Row rows[1024];unsigned q=0;
#ifdef ORACLE
 (void)rows;(void)q;
#endif
 for(unsigned r=0;r<4;r++)for(unsigned i=0;i<230000;i++){
  uint64_t a=nxt(&seed),b=nxt(&seed),c=nxt(&seed);
  F x={.u=(uint64_t)a},y={.u=(uint64_t)b},z={.u=(uint64_t)c},out;
  if(i%3==0)x.u=((uint64_t)a&0x8000000000000000ull)|((edge[(a>>42)%11]+(uint32_t)(b%5)-2)&0x7fffffffffffffffull);
  if(i%5==0)y.u=((uint64_t)b&0x8000000000000000ull)|((edge[(b>>42)%11]+(uint32_t)(c%5)-2)&0x7fffffffffffffffull);
  if(i%7==0)z.u=((uint64_t)c&0x8000000000000000ull)|((edge[(c>>42)%11]+(uint32_t)(a%5)-2)&0x7fffffffffffffffull);
  if(i%11==0){
    x.u=(x.u&0x8000000000000000ull)|0x3ff0000000000000ull;
    y.u=(y.u&0x800000000000ffffull)|0x3ff0000000000000ull;
    z.u=(z.u&0x8000000000000000ull)|(0x3ca0000000000000ull+(uint32_t)(a%7)-3);
  }
  if(i%13==0){
    x.u=(x.u&0x800000000000ffffull)|0x500000000000000ull;
    y.u=(y.u&0x800000000000ffffull)|0x500000000000000ull;
    z.u=(z.u&0x8000000000000000ull)|(1+(c%17));
  }
  if(i%17==0){
    /* Exact product around half one least subnormal, cancellation, or min normal. */
    const uint64_t scale[]={0x3fe0000000000000ull,0x3ff0000000000000ull,0x3fffffffffffffffull};
    x.u=(x.u&0x8000000000000000ull)|(scale[(a>>23)%3]);
    const uint64_t near[]={1,2,3,0x000ffffffffffffeull,0x000fffffffffffffull,0x0010000000000000ull,0x0010000000000001ull};
    y.u=(y.u&0x8000000000000000ull)|near[(b>>19)%7];
    z.u=((x.u^y.u^((c&1)<<63))&0x8000000000000000ull)|
      ((y.u+(c%5)-2)&0x7fffffffffffffffull);
  }
  if(i%23==0){
    /* Product around max finite or overflow, with cancellation to normal. */
    x.u=(x.u&0x8000000000000000ull)|(0x7fefffffffffffffull-(a%5));
    y.u=(y.u&0x8000000000000000ull)|(0x3ff0000000000000ull+(b%7)-3);
    z.u=((x.u^y.u^0x8000000000000000ull)&0x8000000000000000ull)|
         (0x7fefffffffffffffull-(c%5));
  }
  unsigned cw=0x37f|(r<<10),mx=0x1f80|(r<<13)|(i%7==0?0x3f:0);
#ifndef ORACLE
  if(i%41==0)mx|=0x8000;
  if(i%43==0)mx|=0x0040;
  if(i%31==0)cw^=0x0c00;
#endif
  _Alignas(16) unsigned st[7]={cw,i%9==0?0x3f:0,0xffff,0,0,0,0};
  unsigned short sw,outcw;unsigned outmx;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(st),"m"(mx):"memory");
  errno=183;out.f=fma(x.f,y.f,z.f);
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%19==0)printf("%u %016llx %016llx %016llx %016llx\n",r,(unsigned long long)x.u,(unsigned long long)y.u,(unsigned long long)z.u,(unsigned long long)out.u);
#else
  rows[q++]=(Row){out.u,outmx,outcw,sw&0x3f,errno,0,0};
  if(q==1024){if(fwrite(rows,sizeof*rows,q,stdout)!=q)return 2;q=0;}
#endif
 }
#ifndef ORACLE
 return q&&fwrite(rows,sizeof*rows,q,stdout)!=q;
#else
 return 0;
#endif
}

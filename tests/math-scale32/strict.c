#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <limits.h>
typedef union {float f;uint32_t u;} F;
typedef struct {uint32_t y,mx;uint16_t cw,sw,no,pad;} Row;
static uint64_t next(uint64_t *p){uint64_t x=*p;x^=x<<13;x^=x>>7;x^=x<<17;return *p=x;}
int main(void){
 uint64_t seed=0xd318137aa2b9b04e;
 const int64_t extreme[]={INT64_MIN,INT64_MAX,INT_MIN,INT_MAX,-381,-331,-330,-329,-229,-228,-227,-150,-149,-127,-126,-125,-102,0,1,126,127,128,253,254,255,380,381,382};
 const uint32_t edge[]={0,1,2,0x007fffff,0x00800000,0x3f800000,0x7f7fffff,0x7f800000,0x7f800001,0x7fbfffff,0x7fc00000};
 Row rows[1024]; unsigned q=0;
#ifdef ORACLE
 (void)rows;(void)q;
#endif
 for(unsigned rc=0;rc<4;rc++)for(unsigned api=0;api<3;api++)for(unsigned i=0;i<80000;i++){
  uint64_t u=next(&seed),v=next(&seed);
  F x={.u=(uint32_t)u},y;
  if(i%3==0)x.u=((uint32_t)u&0x80000000u)|((edge[(u>>42)%11]+(uint32_t)(v%5)-2)&0x7fffffffu);
  int64_t n=i%3==1 ? extreme[i%28] : i%3==2 && api==2 ? (int64_t)v : (int64_t)(v%1025)-512;
  if(api!=2)n=(int)n;
  unsigned cw=0x37f|((3-rc)<<10),mx=0x1f80|(rc<<13)|(i%7==0?0x3f:0);
#ifndef ORACLE
  if(i%41==0)mx|=0x8000;
  if(i%43==0)mx|=0x0040;
#endif
  _Alignas(16) unsigned st[7]={cw,i%9==0?0x3f:0,0xffff,0,0,0,0};
  unsigned short sw,outcw;unsigned outmx;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(st),"m"(mx):"memory");
  errno=183;
  y.f=api==0?scalbnf(x.f,(int)n):api==1?ldexpf(x.f,(int)n):scalblnf(x.f,(long)n);
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%47==0)printf("%u %08x %lld %08x\n",rc,x.u,(long long)n,y.u);
#else
  rows[q++]=(Row){y.u,outmx,outcw,sw&0x3f,errno,0};
  if(q==1024){if(fwrite(rows,sizeof*rows,q,stdout)!=q)return 2;q=0;}
#endif
 }
#ifndef ORACLE
 return q&&fwrite(rows,sizeof*rows,q,stdout)!=q;
#else
 return 0;
#endif
}

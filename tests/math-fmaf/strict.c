#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
typedef union{float f;uint32_t u;} F;
typedef struct{uint32_t y,mx;uint16_t cw,sw,en,pad;} Row;
static uint64_t nxt(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0x896ba9afa2b9b04e;
 const uint32_t edge[]={0,1,2,0x007fffff,0x00800000,0x3f800000,0x7f7fffff,0x7f800000,0x7f800001,0x7fbfffff,0x7fc00000};
 Row rows[1024];unsigned q=0;
#ifdef ORACLE
 (void)rows;(void)q;
#endif
 for(unsigned r=0;r<4;r++)for(unsigned i=0;i<230000;i++){
  uint64_t a=nxt(&seed),b=nxt(&seed),c=nxt(&seed);
  F x={.u=(uint32_t)a},y={.u=(uint32_t)b},z={.u=(uint32_t)c},out;
  if(i%3==0)x.u=((uint32_t)a&0x80000000u)|((edge[(a>>42)%11]+(uint32_t)(b%5)-2)&0x7fffffffu);
  if(i%5==0)y.u=((uint32_t)b&0x80000000u)|((edge[(b>>42)%11]+(uint32_t)(c%5)-2)&0x7fffffffu);
  if(i%7==0)z.u=((uint32_t)c&0x80000000u)|((edge[(c>>42)%11]+(uint32_t)(a%5)-2)&0x7fffffffu);
  if(i%11==0){
    x.u=(x.u&0x80000000u)|0x3f800000u;
    y.u=(y.u&0x8000ffffu)|0x3f800000u;
    z.u=(z.u&0x80000000u)|(0x33800000u+(uint32_t)(a%7)-3);
  }
  if(i%13==0){
    x.u=(x.u&0x8000ffffu)|0x03800000u;
    y.u=(y.u&0x8000ffffu)|0x03800000u;
    z.u=(z.u&0x80000000u)|(1+(c%17));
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
  errno=183;out.f=fmaf(x.f,y.f,z.f);
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(outcw),"=m"(outmx)::"memory");
#ifdef ORACLE
  if(i%19==0)printf("%u %08x %08x %08x %08x\n",r,x.u,y.u,z.u,out.u);
#else
  rows[q++]=(Row){out.u,outmx,outcw,sw&0x3f,errno,0};
  if(q==1024){if(fwrite(rows,sizeof*rows,q,stdout)!=q)return 2;q=0;}
#endif
 }
#ifndef ORACLE
 return q&&fwrite(rows,sizeof*rows,q,stdout)!=q;
#else
 return 0;
#endif
}

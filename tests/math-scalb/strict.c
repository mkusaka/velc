#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <math.h>
#include <stdio.h>

typedef union{double f;uint64_t u;}D;
typedef union{float f;uint32_t u;}F;
typedef struct{uint64_t bits;uint32_t mx;uint16_t sw,cw,en,p0;uint32_t p1;}Row;
static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(void){
 uint64_t seed=0x734580ab0215ec3du;
 const D dbase[]={{.f=-350},{.f=-324},{.f=-308},{.f=-16},{.f=-15},{.f=-1},{.f=0},{.f=1},{.f=15},{.f=16},{.f=308},{.f=309},{.f=INFINITY},{.f=NAN},{.u=0x7ff0000000000001ull}};
 const F fbase[]={{.f=-46},{.f=-45},{.f=-38},{.f=-8},{.f=-7},{.f=-1},{.f=0},{.f=1},{.f=7},{.f=8},{.f=38},{.f=39},{.f=INFINITY},{.f=NAN},{.u=0x7f800001u}};
#ifndef ORACLE
 Row row[1024];unsigned k=0;
#endif
 for(unsigned rr=0;rr<4;++rr)for(unsigned j=0;j<180000;++j){
  uint64_t a=next(&seed),b=next(&seed),in,out;
  D dx={.u=a},dy,dexp={.u=b}; F fx={.u=(uint32_t)a},fy,fexp={.u=(uint32_t)b};
  unsigned m=0x1f80u|(rr<<13)|(j%13==0?0x3fu:0);
#ifndef ORACLE
  if(j%31==0)m|=0x40;
  if(j%37==0)m|=0x8000;
#endif
  if(j%3==0){dx.u=dbase[(a>>44)%15].u+(b%17)-8;fx.u=fbase[(a>>44)%15].u+(b%17)-8;}
  if(j%5==0){dx.f=(double)((int)(a%512)-256)+(double)(b%4096)/4096.0;fx.f=(float)((int)(a%128)-64)+(float)(b%4096)/4096.0f;}
  if(j%2==0){dexp.f=(double)((int)(b%140001)-70000);fexp.f=(float)((int)(b%140001)-70000);}
  if(j%5==0){dexp.f=(double)((int)(b%3500)-1750);fexp.f=(float)((int)(b%600)-300);}
  if(j%7==0){dexp.f=(double)((int)(b%3500)-1750)+0.5;fexp.f=(float)((int)(b%600)-300)+0.5f;}
  _Alignas(16) unsigned env[7]={0x37f|((j%11==0?(3-rr):rr)<<10),j%7==0?0x3f:0,0xffff,0,0,0,0};
  unsigned p_m;unsigned short sw,cw;
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(env),"m"(m):"memory");
  errno=123;
  if((j&1)==0){dy.f=scalb(dx.f,dexp.f);in=dx.u;out=dy.u;}
  else{fy.f=scalbf(fx.f,fexp.f);in=fx.u;out=fy.u;}
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(cw),"=m"(p_m)::"memory");
#ifdef ORACLE
  if(j%47==0)printf("%u %u %016llx %016llx %016llx\n",j&1,rr,(unsigned long long)in,(unsigned long long)((j&1)?fexp.u:dexp.u),(unsigned long long)out);
#else
  (void)in;row[k++]=(Row){out,p_m,sw,cw,errno,0,0};
  if(k==1024){if(fwrite(row,sizeof(Row),k,stdout)!=k)return 1;k=0;}
#endif
 }
#ifndef ORACLE
 return k&&fwrite(row,sizeof(Row),k,stdout)!=k;
#else
 return 0;
#endif
}

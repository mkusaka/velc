#define _GNU_SOURCE
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef union { double f; uint64_t u; } D;
typedef union { float f; uint32_t u; } F;
typedef struct {uint64_t in,out; uint32_t mx; uint16_t sw,cw,err,api; uint32_t reserved;} Row;
static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
int main(int argc,char **argv){
 uint64_t s=argc>1?strtoull(argv[1],0,0):UINT64_C(0xd3fc7cb3924f0f35);
 unsigned count=argc>2?(unsigned)strtoul(argv[2],0,0):120000;
 const D d[]={{.f=-184},{.f=184},{.f=-172},{.f=172},{.f=-55},{.f=35},{.f=-8},{.f=8},{.f=1},{.f=23},
  {.f=24},{.f=-0.5},{.f=0},{.f=-0.0},{.f=0x1p-54},{.f=-0x1p-54},{.f=INFINITY},{.f=-INFINITY},{.u=0x7ff0000000012345ull},{.u=0xfff8000000012345ull}};
 const F f[]={{.f=-184},{.f=184},{.f=-172},{.f=172},{.f=-55},{.f=35},{.f=-8},{.f=8},{.f=1},{.f=23},
  {.f=24},{.f=-0.5},{.f=0},{.f=-0.0},{.f=0x1p-54},{.f=-0x1p-54},{.f=INFINITY},{.f=-INFINITY},{.u=0x7f801345u},{.u=0xffc12345u}};
 Row buf[1024]; unsigned k=0;
 for(unsigned rc=0;rc<4;++rc)for(unsigned j=0;j<count;++j){
  uint64_t a=next(&s),b=next(&s); D x={.u=a},y;F u={.u=(uint32_t)b},v;
  if(j%3==0){x.u=d[(a>>7)%20].u+(b%17)-8;u.u=f[(b>>7)%20].u+(a%17)-8;}
  if(j%5==0){x.f=((int)(a%480)-240)+(b%1024)/1024.0;u.f=((int)(b%480)-240)+(a%1024)/1024.0f;}
  if(j%17==0){x.f=(int)(a%600)-300;u.f=(int)(b%600)-300;}
  if(j%19==0){x.u=(a&0x800fffffffffffffull);u.u=(b&0x807fffffu);}
  unsigned mx=0x1f80u|(rc<<13)|(j%13==0?0x3fu:0)|(j%31==0?0x40u:0)|(j%37==0?0x8000u:0);
  _Alignas(16) unsigned env[7]={0x37f|((j%11==0?(3-rc):rc)<<10),j%7==0?0x3f:0,0xffff,0,0,0,0};
  __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(env),"m"(mx):"memory");
  errno=123;
  uint64_t in,out;uint16_t sw,cw;
  if(j&1){v.f=tgammaf(u.f);in=u.u;out=v.u;}else{y.f=tgamma(x.f);in=x.u;out=y.u;}
  __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(cw),"=m"(mx)::"memory");
  buf[k++]=(Row){in,out,mx,sw,cw,errno,(j&1),0};
  if(k==1024){if(fwrite(buf,sizeof(Row),k,stdout)!=k)return 1;k=0;}
 }
 return fwrite(buf,sizeof(Row),k,stdout)!=k;
}

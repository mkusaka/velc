#define _GNU_SOURCE
#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef union {long double ld;struct {uint64_t m;uint16_t se;} raw;} Ext;
typedef struct {Ext v[2]; unsigned short sw,cw; unsigned mx,error;} Row;
typedef struct {uint64_t m0,m1;uint16_t e0,e1,sw,cw;uint32_t mx,error;} Rec;
#ifdef IMMEDIATE_X87
extern long double captured(long double,unsigned short*,long double(*)(long double));
#endif
_Static_assert(sizeof(Rec)==32,"32-byte native row");

static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static void run(Row *out, Ext x,unsigned short cw,unsigned m,int op,int alias,int sticky){
 __asm__ volatile("fninit;fldcw %0;ldmxcsr %1"::"m"(cw),"m"(m):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
 if(sticky)__asm__ volatile("fldz;fldz;fdivp;fstp %%st(0)":::"st","st(1)");
 errno=147;
#ifdef IMMEDIATE_X87
 if(op==0)out->v[0].ld=captured(x.ld,&out->sw,sinl);
 if(op==1)out->v[0].ld=captured(x.ld,&out->sw,cosl);
#else
 if(op==0)out->v[0].ld=sinl(x.ld);
 if(op==1)out->v[0].ld=cosl(x.ld);
#endif
 if(op==2){
  long double *b=&out->v[alias?0:1].ld;
  sincosl(x.ld,&out->v[0].ld,b);
 }
#ifdef IMMEDIATE_X87
 if(op==2)__asm__ volatile("fnstsw %0":"=m"(out->sw)::"memory");
 __asm__ volatile("fnstcw %0;stmxcsr %1":"=m"(out->cw),"=m"(out->mx)::"memory");
#else
 __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(out->sw),"=m"(out->cw),"=m"(out->mx)::"memory");
#endif
 out->error=(unsigned)errno;
}
int main(void){
 uint64_t seed=0x5128dcab37f4109dULL;
#ifndef ORACLE
 Rec rows[1024];unsigned at=0;
#endif
 for(unsigned r=0;r<4;r++)for(unsigned p=0;p<3;p++)for(unsigned i=0;i<22000;i++){
  const unsigned ps[]={0,2,3};
  unsigned short cw=(unsigned short)(0x7fu|(r<<10)|(ps[p]<<8));
  unsigned mx=0x1f80u|((r^(i&3))<<13)|(i%11==0?0x8040u:0)|(i%7==0?0x3fu:0);
  uint64_t u=next(&seed),v=next(&seed),j=1ull<<63,sig=j|v;
  uint16_t b=(uint16_t)(u&0x7fff),sign=(u>>48)&0x8000;
  switch(i%14){
    case 0:b=0;sig=v>>1;break;
    case 1:b=0;sig=0;break;
    case 2:b=0;sig=j|(v&65535);break;
    case 3:b=0x7fff;sig=j|(v&0xffff);break;
    case 4:b=0x7fff;sig=j|(j>>1)|(v&0xffff);break;
    case 5:b=0x3ffe;sig=0xc90fdaa22168c000ull+(v%775)-387;break;
    case 6:b=0x3ffe - (u%70);break;
    case 7:b=0x3fff+(u%26);break;
    case 8:b=0x4018;sig=0xc90f000000000000ull+(v%98304)-49152;break;
    case 9:b=0x7ffe - (u%8);break;
    case 10:b=0x3fbf-(u%4);break;
    case 11:b=0x3fdf-(u%4);break;
    case 12:b=0x3fff+(u%25);sig=0xc90fdaa22168c235ULL+(v%17)-8;break;
    default:if(!b||b==0x7fff)b=1;break;
  }
  Ext x={.raw={sig,(uint16_t)(b|sign)}};
  for(unsigned op=0;op<3;op++){
    Row a={0};int alias=i%17==0;
    run(&a,x,cw,mx,op,alias,i%13==0);
#ifdef ORACLE
    if(p==2&&i%179==0&&op<2&&b>=0x3f7f&&b<0x7fff)
      printf("%u %u %04x %016llx %04x %016llx\n",r,op,x.raw.se,(unsigned long long)x.raw.m,a.v[0].raw.se,(unsigned long long)a.v[0].raw.m);
#else
    rows[at++]=(Rec){a.v[0].raw.m,a.v[1].raw.m,a.v[0].raw.se,a.v[1].raw.se,a.sw,a.cw,a.mx,a.error};
    if(at==1024){if(fwrite(rows,sizeof(Rec),at,stdout)!=at)return 2;at=0;}
#endif
  }
 }
#ifdef ORACLE
 return 0;
#else
 return at&&fwrite(rows,sizeof(Rec),at,stdout)!=at;
#endif
}

#include <math.h>
#include <complex.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef union { long double value; struct { uint64_t m; uint16_t se,p0,p1,p2; } raw; } LD;
typedef struct {uint64_t m,im; uint32_t mx; int32_t q; uint16_t se,ie,cw,sw,err,pad; uint32_t pad2;} Row;
_Static_assert(sizeof(LD)==16 && sizeof(Row)==40,"SysV x86-64 objects");
static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static LD value(uint64_t m,uint16_t se){return (LD){.raw={m,se,0,0,0}};}
static LD sample(uint64_t a,uint64_t b,unsigned category) {
 const uint64_t JBIT=1ull<<63;
 const uint16_t sign=(a>>48)&0x8000u;
 int e=(int)(a&0x7fff);
 switch(category%12) {
 case 0:return value(b&~JBIT,sign);                 /* subnormal */
 case 1:return value(JBIT|(b&255),sign);            /* pseudo */
 case 2:return value(JBIT|(b&0x3ff),sign|0x7fff);   /* infinity/sNaN */
 case 3:return value(JBIT|(JBIT>>1)|(b&0xffff),sign|0x7fff); /* qNaN */
 case 4:return value(b&~JBIT,sign|(e?e:3));         /* unnormal */
 case 5:return value(b&~JBIT,sign|0x7fff);          /* unsupported all-ones exponent, J=0 */
 case 6:return value(0,sign);
 case 7:return value(JBIT|(b&0xffff),sign|1);        /* min normal neighborhood */
 case 8:return value(UINT64_MAX-(b&0xffff),sign|0x7ffe);
 default:return value(JBIT|b,sign|(e&&e<0x7fff?e:0x4000));
 }
}
int main(void) {
 uint64_t seed=0xc84053f82df01116;
#ifndef ORACLE
 Row rows[1024]; unsigned at=0;
#endif
 for(unsigned r=0;r<4;r++)for(unsigned p=0;p<3;p++)for(unsigned i=0;i<20000;i++){
    uint64_t a=next(&seed),b=next(&seed),c=next(&seed),d=next(&seed);
    LD x=sample(a,b,i%3==0?(unsigned)(a>>55):10),y=sample(c,d,i%5==0?(unsigned)(d>>54):11);
    uint16_t se=(x.raw.se&0x8000)|0x4001, sy=(y.raw.se&0x8000)|0x4000;
    uint64_t JBIT=1ull<<63;
    if(i%11==0){x=value(JBIT|((b%7)<<60),se);y=value(JBIT|((d%7)<<60),sy);}
    if(i%13==0){x=value((b%32768)+1,x.raw.se&0x8000); y=value((d%31)+1,y.raw.se&0x8000);}
    if(i%17==0){x=value(JBIT|((b%4)<<61),se);y=value(JBIT,sy);} /* exact quotient and half ties */
    if(i%19==0){x=value(UINT64_MAX-(a%31),(x.raw.se&0x8000)|0x7ffe);y=value(d%83+1,y.raw.se&0x8000);}
    if(i%23==0){x=value(JBIT, (x.raw.se&0x8000)|0x7fff); y=value(0,y.raw.se&0x8000);}
    if(i%31==0){x=value(JBIT,0x3fff+2000);y=value(0,0);}
    if(i%37==0){x=value(0xfa00000000000000ull,0x3fff+9);y=value(0,0x8000);}
    LD u=sample(next(&seed),next(&seed),(unsigned)(b>>50)),v=sample(next(&seed),next(&seed),(unsigned)(c>>52));
    if(i%3==0)u=value(JBIT|a,(u.raw.se&0x8000)|0x3fff);
    if(i%7==0)v=value(JBIT|c,(v.raw.se&0x8000)|0x3ffd);
    {
      const unsigned precision[]={0,2,3};
      unsigned cw=0x007fu|(precision[p]<<8)|(r<<10),mx=0x1f80u|((r^(i%7==0?3:0))<<13)|(i%29==0?0x8040u:0);
      _Alignas(16) unsigned init[7]={cw, (i%29==0?0x3fu:0)|(i%17==0?0x4500u:0),0xffff,0,0,0,0};
      unsigned short sw,after; unsigned aftermx; int q=0x1234; (void)q; LD out={0};
      __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(init),"m"(mx):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
      errno=141;
      union {long double complex z;LD lane[2];} argument,exponent,result;
      argument.lane[0]=x;argument.lane[1]=y;
      exponent.lane[0]=u;exponent.lane[1]=v;
      result.z=cpowl(argument.z,exponent.z);
      out=result.lane[0];
      __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(after),"=m"(aftermx)::"memory");
#ifdef ORACLE
      if(p==2 && i%41==0)printf("%u %04x %016llx %04x %016llx %04x %016llx %04x %016llx %04x %016llx %04x %016llx\n",r,x.raw.se,(unsigned long long)x.raw.m,y.raw.se,(unsigned long long)y.raw.m,u.raw.se,(unsigned long long)u.raw.m,v.raw.se,(unsigned long long)v.raw.m,out.raw.se,(unsigned long long)out.raw.m,result.lane[1].raw.se,(unsigned long long)result.lane[1].raw.m);
#else
      rows[at++]=(Row){out.raw.m,result.lane[1].raw.m,aftermx,q,out.raw.se,result.lane[1].raw.se,after,sw,errno,0,0};
      if(at==1024){if(fwrite(rows,sizeof(Row),at,stdout)!=at)return 1;at=0;}
#endif
    }
 }
#ifndef ORACLE
 return at && fwrite(rows,sizeof(Row),at,stdout)!=at;
#else
 return 0;
#endif
}

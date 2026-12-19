#define _GNU_SOURCE
#include <math.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>

typedef union { long double value; struct { uint64_t m; uint16_t se,p0,p1,p2; } raw; } LD;
typedef struct {uint64_t m; uint32_t mx; int32_t q; uint16_t se,cw,sw,err;} Row;
_Static_assert(sizeof(LD)==16 && sizeof(Row)==24,"SysV x86-64 objects");
static uint64_t next(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static LD value(uint64_t m,uint16_t se){return (LD){.raw={m,se,0,0,0}};}
static LD sample(uint64_t a,uint64_t b,unsigned category) {
 const uint64_t I=1ull<<63;
 const uint16_t sign=(a>>48)&0x8000u;
 int e=(int)(a&0x7fff);
 switch(category%12) {
 case 0:return value(b&~I,sign);                 /* subnormal */
 case 1:return value(I|(b&255),sign);            /* pseudo */
 case 2:return value(I|(b&0x3ff),sign|0x7fff);   /* infinity/sNaN */
 case 3:return value(I|(I>>1)|(b&0xffff),sign|0x7fff); /* qNaN */
 case 4:return value(b&~I,sign|(e?e:3));         /* unnormal */
 case 5:return value(b&~I,sign|0x7fff);          /* unsupported all-ones exponent, J=0 */
 case 6:return value(0,sign);
 case 7:return value(I|(b&0xffff),sign|1);        /* min normal neighborhood */
 case 8:return value(UINT64_MAX-(b&0xffff),sign|0x7ffe);
 default:return value(I|b,sign|(e&&e<0x7fff?e:0x4000));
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
    uint64_t I=1ull<<63;
    if(i%11==0){x=value(I|((b%7)<<60),se);y=value(I|((d%7)<<60),sy);}
    if(i%13==0){x=value((b%32768)+1,x.raw.se&0x8000); y=value((d%31)+1,y.raw.se&0x8000);}
    if(i%17==0){x=value(I|((b%4)<<61),se);y=value(I,sy);} /* exact quotient and half ties */
    if(i%19==0){x=value(UINT64_MAX-(a%31),(x.raw.se&0x8000)|0x7ffe);y=value(d%83+1,y.raw.se&0x8000);}
    if(i%23==0){x=value(I, (x.raw.se&0x8000)|0x7fff); y=value(0,y.raw.se&0x8000);}
    if(i%29==0)x=value(I|(a&65535),(x.raw.se&0x8000)|0x3ffe);
    if(i%31==0)x=value(I|(a&65535),(x.raw.se&0x8000)|0x03df);
    if(i%37==0)x=value(UINT64_MAX-(a&255),(x.raw.se&0x8000)|0x3ffe);
    if(i%41==0)x=value(I|(a&255),(x.raw.se&0x8000)|0x3fff);
    if(i%3==0)x=value(I|a,(x.raw.se&0x8000)|0x3ffe);
    if(i%5==0)x=value(I|a,(x.raw.se&0x8000)|(uint16_t)(0x3ffe - (i%71)));
    if(i%47==0)x=value(I,(x.raw.se&0x8000)|0x3fff);
    if(i%53==0)x=value((0xf7ull<<56)+(i%7)-3,(x.raw.se&0x8000)|0x3ffe);
    if(i%7==0){
      static const unsigned cut[]={0x3fbe0000,0x3fde8000,0x3ffd8000,0x3ffed800,0x3fffa000,0x4000b6db,0x4001d555,0x4005d600};
      unsigned e=cut[i%8];
      x=value(((uint64_t)(e&65535)<<48)+(i%17)-8,(x.raw.se&0x8000)|(e>>16));
    }
    if(i%7==0){
      unsigned n=(i/7)%65+1, k=31-__builtin_clz(n);
      x=value(((uint64_t)n<<(63-k))+(i%21)-10,(x.raw.se&0x8000)|(0x3fff+k));
    }
    for(unsigned op=0;op<2;op++){
      const unsigned precision[]={0,2,3};
      unsigned cw=0x007fu|(precision[p]<<8)|(r<<10),mx=0x1f80u|((r^(i%7==0?3:0))<<13)|(i%29==0?0x8040u:0);
      _Alignas(16) unsigned init[7]={cw, (i%29==0?0x3fu:0)|(i%17==0?0x4500u:0),0xffff,0,0,0,0};
      unsigned short sw,after; unsigned aftermx; int q=0x1234; LD out={0};
      __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(init),"m"(mx):"memory");
      errno=141;
      if(op==0)out.value=exp10l(x.value);
      if(op==1)out.value=pow10l(x.value);
      __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(after),"=m"(aftermx)::"memory");
#ifdef ORACLE
      if(p==2&&(i%19==0||i%111==0))printf("%u %u %04x %016llx %04x %016llx %04x %016llx %d\n",r,op,x.raw.se,(unsigned long long)x.raw.m,y.raw.se,(unsigned long long)y.raw.m,out.raw.se,(unsigned long long)out.raw.m,q);
#else
      rows[at++]=(Row){out.raw.m,aftermx,q,out.raw.se,after,sw,errno};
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

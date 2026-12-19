#define _GNU_SOURCE
#include <math.h>
#include <stdint.h>
#include <errno.h>
#include <stdio.h>
typedef union {double f; uint64_t u;} F64;
typedef union {float f; uint32_t u;} F32;
typedef struct {uint64_t bits; uint32_t mx; int32_t sign, err; uint16_t cw,sw;} Row;
_Static_assert(sizeof(Row)==24, "raw record");
static uint64_t next(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
int main(void) {
  uint64_t seed=0x3cf33e32f6f47231ull;
#ifndef ORACLE
  Row rows[512]; unsigned at=0;
#endif
  for(unsigned r=0;r<4;r++) for(unsigned p=0;p<3;p++) for(unsigned i=0;i<30000;i++) {
    uint64_t a=next(&seed), b=next(&seed);
    F64 x={.u=a}; F32 y={.u=(uint32_t)b};
    uint64_t sx=a&(1ull<<63); uint32_t sy=(uint32_t)b&0x80000000u;
    switch(i%13) {
      case 0:x.u=sx; y.u=sy; break;
      case 1:x.u=sx|(a&0xfffffffffffffull);y.u=sy|((uint32_t)b&0x7fffffu);break;
      case 2:x.u=sx|0x7ff0000000000000ull|(a&511);y.u=sy|0x7f800000u|((uint32_t)b&511);break;
      case 3:x.u=sx|0x7ff8000000000000ull|(a&511);y.u=sy|0x7fc00000u|((uint32_t)b&511);break;
      case 4:x.u=sx|(0x3ff0000000000000ull+(a%6ull<<50)+(int)(b%11)-5);
             y.u=sy|(0x3f800000u+((uint32_t)b%6u<<21)+(int)(a%11)-5);break;
      case 5:x.u=sx|((uint64_t)(0x3b8+i%10)<<52)|(b&0xfffffffffffffull);
             y.u=sy|((uint32_t)(103+i%10)<<23)|((uint32_t)a&0x7fffffu);break;
      case 6:x.u=(1ull<<63)|((uint64_t)(0x3fc+i%20)<<52)|(b&0xfffffffffffffull);
             y.u=0x80000000u|((uint32_t)(124+i%20)<<23)|((uint32_t)a&0x7fffffu);break;
      case 7:x.u=sx|((uint64_t)(0x3fc+i%19)<<52)|(b&0xfffffffffffffull);
             y.u=sy|((uint32_t)(124+i%19)<<23)|((uint32_t)a&0x7fffffu);break;
      case 8:x.u=sx|0x7fefffffffffffffull;y.u=sy|0x7f7fffffu;break;
    }
    for(unsigned op=0;op<2;op++) {
      const unsigned pc[]={0,2,3};
      unsigned cw=0x007f|(pc[p]<<8)|(r<<10);
      unsigned mx=0x1f80|((i%23==0?r^3:r)<<13)|(i%37==0?0x8040u:0)|(i%27==0?63u:0);
      _Alignas(16) unsigned fp[7]={cw,i%21==0?0x3fu:0,0xffff,0,0,0,0};
      __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(fp),"m"(mx):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
      int sign=0x5678; errno=141;
      uint64_t out=op ? (F32){.f=lgammaf_r(y.f,&sign)}.u : (F64){.f=lgamma_r(x.f,&sign)}.u;
      unsigned after; unsigned short sw,acw;
      __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(acw),"=m"(after)::"memory");
#ifdef ORACLE
      if(p==2 && i%49==0 && i%37!=0)
        printf("%u %u %016llx %016llx %d\n",op,r,(unsigned long long)(op?y.u:x.u),(unsigned long long)out,sign);
#else
      rows[at++]=(Row){out,after,sign,errno,acw,sw};
      if(at==512){if(fwrite(rows,sizeof(Row),at,stdout)!=at)return 1;at=0;}
#endif
    }
  }
#ifndef ORACLE
  return at&&fwrite(rows,sizeof(Row),at,stdout)!=at;
#else
  return 0;
#endif
}

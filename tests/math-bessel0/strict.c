#define _GNU_SOURCE
#include <math.h>
#include <stdint.h>
#include <errno.h>
#include <stdio.h>
typedef union {double f; uint64_t u;} F64;
typedef struct {uint64_t bits; uint32_t mx; int32_t sign, err; uint16_t cw,sw;} Row;
_Static_assert(sizeof(Row)==24, "raw record");
static uint64_t next(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
int main(void) {
  uint64_t seed=0xc4d5094bad78d056ull;
  const uint32_t boundaries[]={0x38000000,0x3e400000,0x3f200000,0x40000000,0x4006db6d,0x40122e8b,0x40200000,0x48000000,0x7fe00000};
#ifndef ORACLE
  Row rows[512]; unsigned at=0;
#endif
  for(unsigned r=0;r<4;r++) for(unsigned p=0;p<3;p++) for(unsigned i=0;i<20000;i++) {
    uint64_t a=next(&seed), b=next(&seed);
    F64 x={.u=a};
    uint64_t sx=a&(1ull<<63);
    switch(i%13) {
      case 0:x.u=sx; break;
      case 1:x.u=sx|(a&0xfffffffffffffull);break;
      case 2:x.u=sx|0x7ff0000000000000ull|(a&511);break;
      case 3:x.u=sx|0x7ff8000000000000ull|(a&511);break;
      case 4:x.u=sx|(((uint64_t)boundaries[(i/13)%9]<<32)+(b%13)-6);break;
      case 5:x.u=sx|((uint64_t)(0x3f0+i%30)<<52)|(b&0xfffffffffffffull);break;
      case 6:x.u=sx|((uint64_t)(0x400+i%16)<<52)|(b&0xfffffffffffffull);break;
      case 7:x.u=sx|((uint64_t)(0x7fc+i%3)<<52)|(b&0xfffffffffffffull);break;
      case 8:x.u=sx|0x7fefffffffffffffull;break;
      case 9:x.u=sx|((i%2?0x40033d152e971b40ull:0x3fec982eb8d417eaull)+(b%49)-24);break;
    }
    for(unsigned op=0;op<2;op++) {
      const unsigned pc[]={0,2,3};
      unsigned cw=0x007f|(pc[p]<<8)|(r<<10);
      unsigned mx=0x1f80|((i%23==0?r^3:r)<<13)|(i%37==0?0x8040u:0)|(i%27==0?63u:0);
      _Alignas(16) unsigned fp[7]={cw,i%21==0?0x3fu:0,0xffff,0,0,0,0};
      __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(fp),"m"(mx):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
      errno=141;
      uint64_t out=(F64){.f=op ? y0(x.f) : j0(x.f)}.u;
      unsigned after; unsigned short sw,acw;
      __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(acw),"=m"(after)::"memory");
#ifdef ORACLE
      if(p==2 && i%49==0 && i%37!=0)
        printf("%u %u %016llx %016llx\n",op,r,(unsigned long long)x.u,(unsigned long long)out);
#else
      rows[at++]=(Row){out,after,0,errno,acw,sw};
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

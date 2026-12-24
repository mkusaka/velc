#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef union {double f;uint64_t b;} D;
typedef union {float f;uint32_t b;} F;
typedef struct {uint64_t result;uint32_t mx;uint16_t sw,en;} Row;
static uint64_t rnd(uint64_t*s){
 uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;
}
static Row check(unsigned op,unsigned k,uint64_t a,unsigned mx,unsigned cw,unsigned sw){
 _Alignas(16) unsigned state[7]={cw,sw,0xffff,0,0,0,0};
 unsigned short status;unsigned control;uint64_t r;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 errno=183;
 if(k){F x={.b=(uint32_t)a},y={.f=(op==0?asinhf(x.f):op==1?acoshf(x.f):atanhf(x.f))};r=y.b;}
 else{D x={.b=a},y={.f=(op==0?asinh(x.f):op==1?acosh(x.f):atanh(x.f))};r=y.b;}
 unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(control),"=m"(status)::"memory");
 return(Row){r,control,status&63u,en};
}
int main(void){
#ifndef ORACLE
 static Row out[1024];unsigned used=0;
#endif
 for(unsigned op=0;op<3;op++)for(unsigned mode=0;mode<4;mode++)for(unsigned env=0;env<4;env++)for(unsigned k=0;k<2;k++){
  unsigned p=k?23:52,max=k?255:2047;
  uint64_t sign=UINT64_C(1)<<(k?31:63),low=(UINT64_C(1)<<p)-1;
  uint64_t seed=UINT64_C(0xa534ca62678704f3);
  for(unsigned i=0;i<40000;i++){
   uint64_t a=rnd(&seed),s=a&sign;
   const uint64_t hd[]={0x3e50000000000000,0x4190000000000000,0x4000000000000000,0x3ff0000000000000,0x3df0000000000000,0x3fe0000000000000,0x3ff0000000000000,0x3ff2000000000000,0x3ff8000000000000};
   const uint32_t hf[]={0x39800000,0x45800000,0x40000000,0x3f800000,0x2f800000,0x3f000000,0x3f800000,0x3f900000,0x3fc00000};
   if(i>=39600){
      unsigned j=i-39600, edge=j/44;
      if(edge>8)edge=8;
      a=((k?hf[edge]:hd[edge]) + (j%22) - 11) | (j%44>=22?sign:0);
   } else if(i<max*10+10){
    unsigned e=i/10;
    uint64_t edges[]={0,1,2,UINT64_C(1)<<(p-1),low,s|1,s|low,s|(UINT64_C(1)<<(p-1)),(low>>1),rnd(&seed)&(low|sign)};
    a=((uint64_t)e<<p)|edges[i%10];
   }else switch(i%5){
    case 0:a&=sign|low;break; /* subnormals including sparse tails */
    case 1:a=s|((uint64_t)max<<p)|(a&low);break; /* signed payloads */
    case 2:a=s|((uint64_t)(max/2+(int)(a%31)-15)<<p)|(a&low);break;
    default:break;
   }
   if(k)a&=UINT32_MAX;
   unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((i&15u)==1u?0x3fu:(i&15u)==2u?4u:0);
   unsigned cw=0x37f|((mode^3u)<<10),sw=(i&15u)==3u?0x3f:0;
#ifdef ORACLE
   if(env==0 && i%11==0) {
    Row got=check(op,k,a,mx,cw,sw);
    if(printf("%u %u %u %016llx %016llx\n",op,k,mode,(unsigned long long)a,
        (unsigned long long)got.result)<0)return 94;
   }
#else
   out[used++]=check(op,k,a,mx,cw,sw);
   if(used==1024){if(fwrite(out,sizeof *out,used,stdout)!=used)return 94;used=0;}
#endif
  }
 }
 #ifndef ORACLE
 if(used&&fwrite(out,sizeof *out,used,stdout)!=used)return 94;
 #endif
 return 0;
}

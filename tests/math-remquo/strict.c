#define _GNU_SOURCE
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef union {double f;uint64_t b;} D;
typedef union {float f;uint32_t b;} F;
typedef struct {uint64_t result;uint32_t mx;uint16_t sw,en;int q;unsigned pad;} Row;
static uint64_t rnd(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
static Row check(unsigned op,unsigned f,uint64_t a,uint64_t b,unsigned mx,unsigned cw,unsigned sw){
 _Alignas(16) unsigned state[7]={cw,sw,0xffff,0,0,0,0};
 unsigned short status;unsigned control;uint64_t r; int q=0xabe34;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 errno=183;
 if(f){F x={.b=(uint32_t)a},y={.b=(uint32_t)b},z;
   z.f=op==0?remquof(x.f,y.f,&q):op==1?remainderf(x.f,y.f):dremf(x.f,y.f);r=z.b;}
 else{D x={.b=a},y={.b=b},z;
   z.f=op==0?remquo(x.f,y.f,&q):op==1?remainder(x.f,y.f):drem(x.f,y.f);r=z.b;}
 unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(control),"=m"(status)::"memory");
 return (Row){r,control,status&63u,en,q,0};
}
int main(void){
#ifndef ORACLE
 static Row out[1024];unsigned used=0;
#endif
 for(unsigned op=0;op<3;op++)for(unsigned mode=0;mode<4;mode++)for(unsigned env=0;env<4;env++)for(unsigned k=0;k<2;k++){
  unsigned p=k?23:52,max=k?255:2047;
  uint64_t sign=UINT64_C(1)<<(k?31:63),lim=(UINT64_C(1)<<p)-1;
  uint64_t seed=UINT64_C(0x21af0aa1893c2b97);
  uint64_t bins[]={0,1,2,lim,lim+1,((uint64_t)max<<p)-1,(uint64_t)max<<p,((uint64_t)max<<p)|1,
       ((uint64_t)max<<p)|(lim>>1),((uint64_t)max<<p)|lim,((uint64_t)(max/2)<<p),((uint64_t)(max/2+1)<<p)};
  for(unsigned i=0;i<12000;i++){
   uint64_t a=rnd(&seed),b=rnd(&seed),sa=a&sign,sb=b&sign;
   if(i<576){a=bins[(i/4)%12]|((i&1)?sign:0);b=bins[(i/48)%12]|((i&2)?sign:0);}
   else switch(i%7){
    case 0:a&=sign|lim;b&=sign|lim;break;
    case 1:{unsigned e=1+a%(max-2);a=sa|((uint64_t)e<<p)|(a&lim);b=sb|((uint64_t)(e+1)<<p)|(b&lim);break;}
    case 2:{unsigned e=3+a%(max-4);a=sa|((uint64_t)(e+1)<<p);b=sb|((uint64_t)e<<p)|(lim>>1);break;}
    case 3:{unsigned e=1+a%(max-1);a=sa|((uint64_t)e<<p)|(a&lim);b=sb|((uint64_t)e<<p)|(b&lim);break;}
    case 4:a=sa|((uint64_t)(max-1)<<p)|(a&lim);b=sb|(b&lim);break;
    default:break;
   }
   if(k){a&=UINT32_MAX;b&=UINT32_MAX;}
   unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((i&15u)==1u?0x3fu:(i&15u)==2u?4u:0);
   unsigned cw=0x37f|((mode^3u)<<10),sw=(i&15u)==3u?0x3f:0;
#ifndef ORACLE
   out[used++]=check(op,k,a,b,mx,cw,sw);
   if(used==1024){if(fwrite(out,sizeof *out,used,stdout)!=used)return 94;used=0;}
#else
   if(op==0 && env==0 && i%9==0){
    Row r=check(op,k,a,b,mx,cw,sw);
    if(printf("%u %u %016llx %016llx %016llx %d\n",k,mode,(unsigned long long)a,(unsigned long long)b,(unsigned long long)r.result,r.q)<0)return 94;
   }
#endif
  }
 }
#ifndef ORACLE
 if(used&&fwrite(out,sizeof *out,used,stdout)!=used)return 94;
#endif
 return 0;
}

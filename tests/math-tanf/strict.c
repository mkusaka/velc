#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
typedef union{float f;uint32_t b;} F;
typedef struct{uint32_t result,mx;uint16_t sw,en;} Row;
static uint32_t rnd(uint32_t*s){uint32_t v=*s;v^=v<<13;v^=v>>17;v^=v<<5;return *s=v;}
static Row check(uint32_t a,uint32_t b,unsigned mx,unsigned cw,unsigned sw){
 _Alignas(16) unsigned state[7]={cw,sw,0xffff,0,0,0,0};
 unsigned short status;unsigned control;F x={.b=a},y={.b=b};
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 (void)y;errno=183;F z={.f=tanf(x.f)};unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(control),"=m"(status)::"memory");
 return(Row){z.b,control,status&63u,en};
}
int main(void){
 const uint32_t edge[]={0,1,2,0x3fffff,0x7fffff,0x800000,0x800001,0x3effffff,0x3f000000,0x3f000001,0x3f7ff000,0x3f7ffffe,0x3f7fffff,0x3f800000,0x3f800001,0x3f800002,0x3f801000,0x3fc00000,0x3fffffff,0x40000000,0x40000001,0x40200000,0x40400000,0x3f490fda,0x3f490fdb,0x3f490fdc,0x3fc90fda,0x3fc90fdb,0x3fc90fdc,0x4016cbe2,0x4016cbe3,0x4016cbe4,0x407b53d0,0x407b53d1,0x407b53d2,0x40afedde,0x40afeddf,0x40afede0,0x40e231d4,0x40e231d5,0x40e231d6,0x4dc90fda,0x4dc90fdb,0x4dc90fdc,0x7f7fffff,0x7f800000,0x7f800001,0x7f81abcd,0x7fc01002,0x7feeeeee,0x7fffffffu};
 enum{N=sizeof edge/sizeof *edge,K=N*N*4};
#ifndef ORACLE
 static Row out[1024];unsigned used=0;
#endif
 for(unsigned mode=0;mode<4;mode++)for(unsigned env=0;env<4;env++){
  uint32_t seed=0x7a675dc1u;
  for(unsigned i=0;i<K+100000;i++){
   uint32_t a=rnd(&seed),b=rnd(&seed),sa=a&0x80000000u,sb=b&0x80000000u;
   if(i<K){a=edge[(i/4)/N]|((i&1u)?0x80000000u:0);b=edge[(i/4)%N]|((i&2u)?0x80000000u:0);}
   else switch(i%8){
    case 0:a=(a&0x7fffffu)|((120+b%15)<<23);b=(b&0x807fffffu)|((120+a%15)<<23);break;
    case 1:a=0x3fc90fdbu+(int)(a%2049)-1024;a|=sa;break;
    case 2:a=0x7fffffu&a;b=(b&0x807fffffu)|((123+a%9)<<23);break;
    case 3:a=0x40fb53d1u+(int)(a%2049)-1024;a|=sa;break;
    case 4:a=sa|(a&0x7fffffu);b=sb|(b&0x7fffffu);break;
    case 5:a=(a&0x807fffffu)|((154+b%101)<<23);b=sb|(0x4b000000u+(b%1025));break;
    default:break;
   }
   unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((i&15u)==1u?0x3fu:(i&15u)==2u?4u:0);
   unsigned cw=0x37f|((mode^3u)<<10),sw=(i&15u)==3u?0x3f:0;
#ifndef ORACLE
   out[used++]=check(a,b,mx,cw,sw);
   if(used==1024){if(fwrite(out,sizeof *out,used,stdout)!=used)return 94;used=0;}
#else
   if(env==0 && i%(i<K?17:57)==0){
     Row q=check(a,b,mx,cw,sw);
     if(printf("%u %08x %08x %08x\n",mode,a,b,q.result)<0)return 94;
   }
#endif
  }
 }
#ifndef ORACLE
 if(used&&fwrite(out,sizeof *out,used,stdout)!=used)return 94;
#endif
 return 0;
}

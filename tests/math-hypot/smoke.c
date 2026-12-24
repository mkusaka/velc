#define _GNU_SOURCE 1
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef PAIRED
#include <dlfcn.h>
#include <sys/stat.h>
#endif
typedef union {double fp;uint64_t u;} D;
typedef union {float fp;uint32_t u;} F;
typedef struct {double(*d)(double,double);float(*f)(float,float);} Ops;
typedef struct {uint64_t result;uint32_t mx;uint16_t sw,en;} Row;
#ifdef PAIRED
static void *owned(void*h,const char*path,const char*name){
 Dl_info d;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&d)||stat(path,&a)||stat(d.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(92);
 return p;
}
static Ops bind(const char *path){
 void*h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 return (Ops){(double(*)(double,double))owned(h,path,"hypot"),(float(*)(float,float))owned(h,path,"hypotf")};
}
#endif
static Row check(const Ops*o,int f,uint64_t a,uint64_t b,unsigned mx,unsigned f87,unsigned s87){
 _Alignas(16) unsigned state[7]={f87,s87,0xffff,0,0,0,0};
 unsigned short sw; unsigned got; uint64_t res;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 errno=183;
 if(f){F x={.u=(uint32_t)a},y={.u=(uint32_t)b},r={.fp=o->f(x.fp,y.fp)};res=r.u;}
 else{D x={.u=a},y={.u=b},r={.fp=o->d(x.fp,y.fp)};res=r.u;}
 unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(got),"=m"(sw)::"memory");
 return (Row){res,got,sw&63u,en};
}
static uint64_t rnd(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
int main(int argc,char**argv){
#ifdef PAIRED
 if(argc!=3)return 64;
 Ops a=bind(argv[1]),b=bind(argv[2]);const Ops *o=&a,*p=&b;
#else
 (void)argc;(void)argv;const Ops impl={hypot,hypotf};const Ops*o=&impl,*p=NULL;
#endif
 const uint64_t xd[]={0,1,2,0xfffffffffffff,0x10000000000000,0x10000000000001,0x23cfffffffffffff,0x23d0000000000000,0x23d0000000000001,0x3fefffffffffffff,0x3ff0000000000000,0x3ff0000000000001,0x5fdfffffffffffff,0x5fe0000000000000,0x5fe0000000000001,0x7fefffffffffffff,0x7ff0000000000000,0x7ff0000000000001,0x7ff400abcdef0000,0x7ff800abcdef0000,0x7ff800fedcba0000};
 const uint32_t xf[]={0,1,2,0x7fffff,0x800000,0x800001,0x217fffff,0x21800000,0x21800001,0x3f7fffff,0x3f800000,0x3f800001,0x5d7fffff,0x5d800000,0x5d800001,0x7f7fffff,0x7f800000,0x7f800001,0x7fa0abcd,0x7fc0abcd,0x7fc0fedc};
 static Row batch[1024];unsigned used=0,count=0,bad=0;
 enum {N=sizeof xd/sizeof *xd,EDGE=N*N*4,RANDOM=18000};
 for(unsigned mode=0;mode<4;mode++)for(unsigned env=0;env<4;env++)for(int f=0;f<2;f++){
  uint64_t seed=0x413b495ef063722d;
  const unsigned eb=f?23:52,bias=f?127:1023;const uint64_t sign=f?UINT64_C(1)<<31:UINT64_C(1)<<63;
  const uint64_t mant=(UINT64_C(1)<<eb)-1;
  for(unsigned i=0;i<EDGE+RANDOM;i++){
   unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((i&15u)==1u?0x3fu:(i&15u)==2u?4u:0);
   unsigned cw=0x37f|((mode^3u)<<10),sw=(i&15u)==3u?0x3f:0;
   uint64_t a,b;
   if(i<EDGE){a=(f?xf[(i/4)/N]:xd[(i/4)/N])|((i&1)?sign:0);b=(f?xf[(i/4)%N]:xd[(i/4)%N])|((i&2)?sign:0);}
   else{
    a=rnd(&seed);b=rnd(&seed);
    if(i%6==1){
     const uint64_t e=a%(2*bias+1);
     a=(a&(sign|mant))|(e<<eb);b=(b&(sign|mant))|(e<<eb);
    }else if(i%6==2){
     const uint64_t e=(i%12==2)?bias-(f?60:450):bias+(f?60:510);
     const uint64_t e2=e+(a%5)-2;
     a=(a&(sign|mant))|(e2<<eb);b=(b&(sign|mant))|((e+(b%5)-2)<<eb);
    }else if(i%6==3){
     const uint64_t e=bias+100-(a%200);
     a=(a&(sign|mant))|(e<<eb);b=(b&(sign|mant))|((e-(f?25:64)+(b%5)-2)<<eb);
    }else if(i%6==4){a&=sign|mant;b&=sign|mant;}
   }
   Row r=check(o,f,a,b,mx,cw,sw);++count;
   if(p){
    Row q=check(p,f,a,b,mx,cw,sw);
    if(memcmp(&r,&q,sizeof r)){
     fprintf(stderr,"f%d mode %u env %u (%016llx,%016llx) got %016llx:%x:%x:%d want %016llx:%x:%x:%d\n",f?32:64,mode,env,(unsigned long long)a,(unsigned long long)b,(unsigned long long)r.result,r.mx,r.sw,r.en,(unsigned long long)q.result,q.mx,q.sw,q.en);
     if(++bad>=16)return 93;
    }
   }else{
    batch[used++]=r;
    if(used==1024){if(fwrite(batch,sizeof *batch,used,stdout)!=used)return 94;used=0;}
   }
  }
 }
 if(used&&fwrite(batch,sizeof *batch,used,stdout)!=used)return 94;
 if(p)printf("hypot strict %u calls, mismatches %u\n",count,bad);
 return bad!=0;
}

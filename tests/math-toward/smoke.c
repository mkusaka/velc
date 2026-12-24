#define _GNU_SOURCE 1
#include <errno.h>
#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef PAIRED
#include <dlfcn.h>
#include <sys/stat.h>
#endif
typedef union {double fp;uint64_t bits;} B64;
typedef union {float fp;uint32_t bits;} B32;
typedef union {long double fp;struct{uint64_t m;uint16_t se;} raw;} B80;
typedef struct {double(*d)(double,long double);float(*f)(float,long double);} Ops;
#ifdef PAIRED
static void *owned(void*h,const char*path,const char*name){
 Dl_info d;struct stat a,b;void*p=dlsym(h,name);
 if(!p||!dladdr(p,&d)||stat(path,&a)||stat(d.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(92);
 return p;
}
static Ops bind(const char *path){
 void*h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 if(!h){fprintf(stderr,"%s\n",dlerror());exit(91);}
 return (Ops){(double(*)(double,long double))owned(h,path,"nexttoward"),(float(*)(float,long double))owned(h,path,"nexttowardf")};
}
#else
static const Ops link_ops={nexttoward,nexttowardf};
#endif
typedef struct{uint64_t bits;uint32_t mx;uint16_t sw,en;} Row;
static Row call(const Ops*o,int is32,uint64_t raw,uint64_t m,uint16_t se,unsigned mx,unsigned fcw,unsigned x87){
 B64 x={.bits=raw};B32 xf={.bits=(uint32_t)raw};B80 y={.raw={m,se}};
 _Alignas(16) unsigned state[7]={fcw,x87,0xffff,0,0,0,0};
 unsigned short sw;unsigned got;uint64_t result;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 errno=139;
 if(is32){B32 s={.fp=o->f(xf.fp,y.fp)};result=s.bits;}
 else{B64 r={.fp=o->d(x.fp,y.fp)};result=r.bits;}
 const unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(got),"=m"(sw)::"memory");
 return (Row){result,got,sw&63u,en};
}
static uint64_t rnd(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
int main(int argc,char**argv){
 _Static_assert(sizeof(long double)==16 && LDBL_MANT_DIG==64 && sizeof(Row)==16,"Linux binary80 ABI");
#ifdef PAIRED
 if(argc!=3)return 64;
 Ops a=bind(argv[1]),b=bind(argv[2]);const Ops *o=&a,*p=&b;
#else
 (void)argc;(void)argv;const Ops*o=&link_ops,*p=NULL;
#endif
 const uint64_t xd[]={0,1,2,0xfffffffffffff,0x10000000000000,0x10000000000001,0x3fefffffffffffff,0x3ff0000000000000,0x3ff0000000000001,0x7fefffffffffffff,0x7ff0000000000000,0x7ff0000000000001,0x7ff80000abcd0000};
 const uint32_t xf[]={0,1,2,0x7fffff,0x800000,0x800001,0x3f7fffff,0x3f800000,0x3f800001,0x7f7fffff,0x7f800000,0x7f800001,0x7fc0abcd};
 const B80 yy[]={
 {.raw={0,0}}, {.raw={1,0}}, {.raw={2,0}}, {.raw={0x7fffffffffffffff,0}}, {.raw={0x8000000000000000,0}}, {.raw={0x8000000000000000,1}},
 {.raw={0xffffffffffffffff,0x3ffe}}, {.raw={0x8000000000000000,0x3fff}}, {.raw={0x8000000000000001,0x3fff}},
 {.raw={0xffffffffffffffff,0x7ffe}}, {.raw={0x8000000000000000,0x7fff}}, {.raw={0x8000000000000001,0x7fff}}, {.raw={0xc000000000012345,0x7fff}}, {.raw={1,0x7fff}}, {.raw={1,0x3fff}}};
 static Row output[1024];unsigned used=0,count=0,bad=0;
 for(unsigned mode=0;mode<4;mode++)for(unsigned env=0;env<4;env++)for(int is32=0;is32<2;is32++){
  uint64_t seed=0x314162b3f09ade71;
  for(unsigned j=0;j<1560+12000;j++){
   uint64_t x,m;uint16_t se;
   unsigned jmode=(j&4u)?(mode^3u):mode,prec=(j%3==0 ? 0u : j%3==1 ? 2u : 3u);
   unsigned fcw=0x7f|(prec<<8)|(jmode<<10);
   unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((j&15u)==1u?63u:(j&15u)==2u?0x4u:0);
   unsigned sw=(j&15u)==3u?63u:0;
   if(j<1560){unsigned k=(j/120)%13,l=((j/4)%15);x=(is32?xf[k]:xd[k])|((uint64_t)(j&1)<<(is32?31:63));m=yy[l].raw.m;se=yy[l].raw.se|((j&2u)?0x8000u:0);}
   else{
    x=rnd(&seed);m=rnd(&seed);se=(uint16_t)rnd(&seed);
    if(j%5==0){ // one binary80 lattice step around a binary32/64 normal value, narrower representation often unchanged
     unsigned size=is32?23u:52u,bias=is32?127u:1023u;
     unsigned exp=1u+(unsigned)(x%((bias<<1)-1u));
     uint64_t sign=(x&1)<<(is32?31:63);
     x=(x&((UINT64_C(1)<<size)-1))|((uint64_t)exp<<size)|sign;
     m=(UINT64_C(1)<<63)|((x&((UINT64_C(1)<<size)-1))<<(63-size));
     se=(uint16_t)(16383u+exp-bias)|((sign!=0)?0x8000u:0);
     if(j%3==1)m++;
     if(j%3==2){if(m==(UINT64_C(1)<<63)){--se;m=UINT64_MAX;}else --m;}
    }else if(j%5==1){m|=UINT64_C(1)<<63;}
   }
   Row ra=call(o,is32,x,m,se,mx,fcw,sw);++count;
   if(!p){
    output[used++]=ra;
    if(used==1024){if(fwrite(output,sizeof *output,used,stdout)!=used)return 94;used=0;}
   }else{
    Row rb=call(p,is32,x,m,se,mx,fcw,sw);
    if(memcmp(&ra,&rb,sizeof ra)){
     fprintf(stderr,"fp%d x=%016llx y=%04x:%016llx mx=%x cw=%x got %016llx:%x:%x:%d want %016llx:%x:%x:%d\n",is32?32:64,(unsigned long long)x,se,(unsigned long long)m,mx,fcw,(unsigned long long)ra.bits,ra.mx,ra.sw,ra.en,(unsigned long long)rb.bits,rb.mx,rb.sw,rb.en);
     if(++bad>=16)return 93;
    }
   }
  }
 }
 if(used&&fwrite(output,sizeof *output,used,stdout)!=used)return 94;
 if(p)printf("nexttoward strict %u calls, mismatches %u\n",count,bad);
 return bad!=0;
}

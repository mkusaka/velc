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
typedef union {long double x;struct{uint64_t m;uint16_t se;} b;} B;
typedef long double(*Fn)(long double,long double);
typedef struct {uint64_t m;uint32_t mx;uint16_t se,sw,en,pad[3];} Row;
#ifdef PAIRED
static Fn bind(const char*path,int k){
 const char*name=k?"nexttowardl":"nextafterl"; void*h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 Dl_info d;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&d)||stat(path,&a)||stat(d.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(92);
 return (Fn)p;
}
#else
static Fn funcs[]={nextafterl,nexttowardl};
#endif
static Row call(Fn f,B x,B y,unsigned mx,unsigned fcw,unsigned sw0){
 _Alignas(16) unsigned env[7]={fcw,sw0,0xffff,0,0,0,0};
 unsigned short sw;unsigned got;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(env),"m"(mx):"memory");
 errno=139;
 B z={.x=f(x.x,y.x)};const unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(got),"=m"(sw)::"memory");
 return (Row){z.b.m,got,z.b.se,sw&63u,en,{0,0,0}};
}
static uint64_t rnd(uint64_t*s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
static const B e[]={
 {.b={0,0}}, {.b={1,0}}, {.b={2,0}}, {.b={0x7fffffffffffffff,0}}, {.b={0x8000000000000000,0}}, {.b={0xffffffffffffffff,0}},
 {.b={0x8000000000000000,1}}, {.b={0x8000000000000001,1}}, {.b={0xffffffffffffffff,1}}, {.b={0x8000000000000000,2}},
 {.b={0xffffffffffffffff,0x3ffe}}, {.b={0x8000000000000000,0x3fff}}, {.b={0x8000000000000001,0x3fff}}, {.b={0xffffffffffffffff,0x7ffe}},
 {.b={0x8000000000000000,0x7fff}}, {.b={0x8000000000000001,0x7fff}}, {.b={0xc000000000012345,0x7fff}}, {.b={1,0x7fff}}, {.b={1,0x3fff}}, {.b={0,0x3fff}}
};
int main(int argc,char**argv){
 _Static_assert(sizeof(long double)==16 && LDBL_MANT_DIG==64 && sizeof(Row)==24,"binary80 ABI");
#ifdef PAIRED
 if(argc!=3)return 64;
#else
 (void)argc;(void)argv;
#endif
 static Row batch[1024];unsigned used=0,count=0,bad=0;
 enum {N=sizeof e/sizeof *e,EDGE=N*N*4,RANDOM=7200};
 for(int k=0;k<2;k++){
#ifdef PAIRED
  Fn f=bind(argv[1],k),g=bind(argv[2],k);
#else
  Fn f=funcs[k],g=NULL;
#endif
  for(unsigned mode=0;mode<4;mode++)for(unsigned pc=0;pc<3;pc++){
   uint64_t seed=0x196bc32da4404b5b;
   for(unsigned i=0;i<EDGE+RANDOM;i++){
    B x,y;
    const unsigned cw=0x7f|((pc==0?0:pc==1?2:3)<<8)|(mode<<10);
    const unsigned mx=0x1f80|((mode^3u)<<13)|((i&4u)?0x8040u:0)|((i&15u)==1u?0x3f:0);
    const unsigned sw=(i&15u)==2u?0x3f:(i&15u)==3u?0x04:0;
    if(i<EDGE){x=e[(i/4)/N];y=e[(i/4)%N];x.b.se|=(i&1u)?0x8000u:0;y.b.se|=(i&2u)?0x8000u:0;}
    else{
     x=(B){.b={rnd(&seed),(uint16_t)rnd(&seed)}};
     y=(B){.b={rnd(&seed),(uint16_t)rnd(&seed)}};
     if(i%5==0){x.b.m|=UINT64_C(1)<<63;y.b.m|=UINT64_C(1)<<63;}
     if(i%5==1){x.b.se&=32768;y.b.se&=32768;x.b.m>>=1;y.b.m>>=1;}
     if(i%5==2){x.b.m|=UINT64_C(1)<<63;y=x;++y.b.m;}
     if(i%5==3){x.b.m|=UINT64_C(1)<<63;y=x;}
    }
    Row a=call(f,x,y,mx,cw,sw);++count;
    if(g){
     Row b=call(g,x,y,mx,cw,sw);
     if(memcmp(&a,&b,sizeof a)){
      fprintf(stderr,"op %d x %04x:%016llx y %04x:%016llx cw %x mx %x got %04x:%016llx%04x:%x:%d expected %04x:%016llx%04x:%x:%d\n",k,x.b.se,(unsigned long long)x.b.m,y.b.se,(unsigned long long)y.b.m,cw,mx,a.se,(unsigned long long)a.m,a.mx,a.sw,a.en,b.se,(unsigned long long)b.m,b.mx,b.sw,b.en);
      if(++bad>=16)return 93;
     }
    }else{
     batch[used++]=a;
     if(used==1024){if(fwrite(batch,sizeof *batch,used,stdout)!=used)return 94;used=0;}
    }
   }
  }
 }
 if(used&&fwrite(batch,sizeof *batch,used,stdout)!=used)return 94;
#ifdef PAIRED
 printf("nextafterl/nexttowardl strict %u cases, mismatches %u\n",count,bad);
#endif
 return bad!=0;
}

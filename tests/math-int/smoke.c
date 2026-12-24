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
typedef union {double fp;uint64_t bits;} B64;
typedef union {float fp;uint32_t bits;} B32;
typedef struct {
 long(*l[2])(double); long long(*ll[2])(double);
 long(*lf[2])(float); long long(*llf[2])(float);
 int(*i)(double);int(*iff)(float);
 double(*log)(double);float(*logf)(float);
} Ops;
#ifdef PAIRED
static const char* const names[]={"lrint","lround","llrint","llround","lrintf","lroundf","llrintf","llroundf","ilogb","ilogbf","logb","logbf"};
static void bind(Ops*o,const char* path) {
 void*h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 if(!h){fprintf(stderr,"%s\n",dlerror());exit(91);}
 void*f[12];
 for(int i=0;i<12;i++){
  Dl_info d;struct stat a,b;
  if(!(f[i]=dlsym(h,names[i]))||!dladdr(f[i],&d)||stat(path,&a)||stat(d.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(92);
 }
 for(int i=0;i<2;i++){
  o->l[i]=(long(*)(double))f[i];o->ll[i]=(long long(*)(double))f[i+2];
  o->lf[i]=(long(*)(float))f[i+4];o->llf[i]=(long long(*)(float))f[i+6];
 }
 o->i=(int(*)(double))f[8];o->iff=(int(*)(float))f[9];o->log=(double(*)(double))f[10];o->logf=(float(*)(float))f[11];
}
#else
static const Ops link_ops={{lrint,lround},{llrint,llround},{lrintf,lroundf},{llrintf,llroundf},ilogb,ilogbf,logb,logbf};
#endif
typedef struct { uint64_t bits; uint32_t mx; uint16_t sw; uint16_t en; } Row;
static Row call(const Ops*o,uint64_t raw,int i,unsigned mx,unsigned mode,unsigned x87){
 _Alignas(16) unsigned state[7]={0x37f|(mode<<10),x87,0xffff,0,0,0,0};
 unsigned short sw; unsigned got; uint64_t res=0;
 B64 x={.bits=raw},r; B32 y={.bits=(uint32_t)raw},s;
 __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(mx):"memory");
 errno=187;
 switch(i){
  case 0: case 1:res=(uint64_t)o->l[i](x.fp); break;
  case 2: case 3:res=(uint64_t)o->ll[i-2](x.fp);break;
  case 4: case 5:res=(uint64_t)o->lf[i-4](y.fp);break;
  case 6: case 7:res=(uint64_t)o->llf[i-6](y.fp);break;
  case 8:res=(uint64_t)(unsigned)o->i(x.fp);break;
  case 9:res=(uint64_t)(unsigned)o->iff(y.fp);break;
  case 10:r.fp=o->log(x.fp);res=r.bits;break;
  case 11:s.fp=o->logf(y.fp);res=s.bits;break;
  default:abort();
 }
 const unsigned en=(unsigned)errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(got),"=m"(sw)::"memory");
 return (Row){res,got,sw&63u,en};
}
static uint64_t rng(uint64_t*s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static int check(const Ops*o,const Ops*p,uint64_t raw,int i,unsigned mode,unsigned env,unsigned n) {
 unsigned mx=0x1f80|(mode<<13)|((env&1u)<<6)|((env&2u)<<14)|((n&7u)==1u?0x3f:(n&7u)==2u?0x04:0);
 unsigned x87=(n&7u)==3u?63u:0;
 Row a=call(o,raw,i,mx,mode,x87);
 if (!p) return fwrite(&a,sizeof a,1,stdout)!=1;
 Row b=call(p,raw,i,mx,mode,x87);
 if(!memcmp(&a,&b,sizeof a)) return 0;
 fprintf(stderr,"op %d mode %u env %u raw %016llx got %016llx:%x:%x:%d expected %016llx:%x:%x:%d\n",i,mode,env,(unsigned long long)raw,(unsigned long long)a.bits,a.mx,a.sw,a.en,(unsigned long long)b.bits,b.mx,b.sw,b.en);
 return 1;
}
int main(int argc,char**argv){
#ifdef PAIRED
 if(argc!=3)return 94;
 Ops a,b;bind(&a,argv[1]);bind(&b,argv[2]); const Ops *o=&a,*p=&b;
#else
 (void)argc;(void)argv; const Ops *o=&link_ops,*p=NULL;
#endif
 const uint64_t e64[]={0,1,2,0xfffffffffffff,0x10000000000000,0x10000000000001,0x3fdfffffffffffff,0x3fe0000000000000,0x3fe0000000000001,0x3ff0000000000000,0x3ff8000000000000,0x4004000000000000,0x432fffffffffffff,0x4330000000000000,0x4330000000000001,0x43dfffffffffffff,0x43e0000000000000,0x43e0000000000001,0x7fefffffffffffff,0x7ff0000000000000,0x7ff0000000000001,0x7ff8000000034567};
 const uint32_t e32[]={0,1,2,0x7fffff,0x800000,0x800001,0x3effffff,0x3f000000,0x3f000001,0x3f800000,0x3fc00000,0x40200000,0x4affffff,0x4b000000,0x4b000001,0x5effffff,0x5f000000,0x5f000001,0x7f7fffff,0x7f800000,0x7f800001,0x7fc34567};
 _Static_assert(sizeof(long)==8 && sizeof(long long)==8 && sizeof(Row)==16,"Linux x86-64 ABI");
 unsigned count=0, mismatches=0;
 for(unsigned mode=0;mode<4;mode++) for(unsigned env=0;env<4;env++) for(int i=0;i<12;i++){
  unsigned is32=(i>=4&&i<=7)||i==9||i==11;
  uint64_t sign=is32 ? UINT64_C(1)<<31 : UINT64_C(1)<<63;
  uint64_t seed=0x7b05a62c314673c9;
  for(unsigned j=0;j<44+2600;j++){
   uint64_t x=rng(&seed);
   if(j<44)x=(is32?e32[j/2]:e64[j/2])|((j&1u)?sign:0);
   else if(j%4==1)x=(x&((sign>>11)-1))|((j&1u)?sign:0); /* subnormal/near zero stress */
   else if(j%4==2){
    if(is32)x=(x&0x807fffff)|((uint64_t)(120+j%44)<<23);
    else x=(x&UINT64_C(0x800fffffffffffff))|((uint64_t)(1000+j%88)<<52);
   }
   ++count;
   if(check(o,p,x,i,mode,env,j)&&++mismatches>=12)return 93;
  }
 }
 if(p)printf("int-math strict %u calls, mismatches %u\n",count,mismatches);
 return mismatches!=0;
}

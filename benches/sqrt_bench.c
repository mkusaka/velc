#define _GNU_SOURCE
#include <dlfcn.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <time.h>
enum { N=2048, R=2048 };
typedef union {uint64_t u;double f;} D;
typedef union {uint32_t u;float f;} F;
static D da[N];static F fa[N];
static uint64_t stamp(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC_RAW,&t))exit(80);return 1000000000ull*(uint64_t)t.tv_sec+(uint64_t)t.tv_nsec;}
static uint64_t bits(uint64_t *s) {uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static int owned(void *p,const char *filename){ Dl_info di;struct stat x,y;
 return p && dladdr(p,&di) && !stat(di.dli_fname,&x)&&!stat(filename,&y)&&x.st_dev==y.st_dev&&x.st_ino==y.st_ino;
}
int main(int argc,char**argv){
 if(argc!=3)return 64;
 void*h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);if(!h)return 65;
 void*d=dlsym(h,"sqrt"),*f=dlsym(h,"sqrtf");if(!owned(d,argv[2])||!owned(f,argv[2]))return 66;
 double(*sq)(double)=(double(*)(double))d;float(*sf)(float)=(float(*)(float))f;
 for(int mix=0;mix<2;mix++){
  uint64_t seed=UINT64_C(0x36937ba91457);
  for(int i=0;i<N;i++){
   da[i].u=(bits(&seed)&UINT64_C(0x000fffffffffffff))|UINT64_C(0x3ff0000000000000);
   fa[i].u=((uint32_t)bits(&seed)&0x7fffff)|0x3f800000;
   if(mix&&i%16==0){da[i].u=i&16?UINT64_C(0x7ff0000000000000):UINT64_C(0x8000000000000000);fa[i].u=i&16?0x7f800000:0x80000000;}
  }
  for(int t=0;t<2;t++){
   uint64_t sum=0,begin=stamp();
   if(!t){for(int j=0;j<R;j++)for(int i=0;i<N;i++){D x={.f=sq(da[i].f)};sum+=x.u;}}
   else{for(int j=0;j<R;j++)for(int i=0;i<N;i++){F x={.f=sf(fa[i].f)};sum+=x.u;}}
   uint64_t dt=stamp()-begin;if(!dt)return 67;
   printf("%s,%s,%u,%"PRIu64",%016"PRIx64"\n",t?"sqrtf":"sqrt",mix?"one-in-16-special":"positive-normal",R*N,dt,sum);
  }
 }
 return 0;
}

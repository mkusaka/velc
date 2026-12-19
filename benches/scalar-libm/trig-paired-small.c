#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <time.h>
typedef double (*fn)(double);
typedef union { double x; uint64_t raw; } bits;
static double xs[2048];
static uint64_t next(uint64_t *s){uint64_t v=*s;v^=v<<13;v^=v>>7;v^=v<<17;return *s=v;}
static uint64_t ns(void){struct timespec t;if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t))exit(86);return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;}
static fn load(const char* file,const char* symbol){
  void*h=dlopen(file,RTLD_NOW|RTLD_LOCAL); void *f=h?dlsym(h,symbol):NULL;
  struct stat a,b; Dl_info di;
  if(!f||!dladdr(f,&di)||stat(file,&a)||stat(di.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(87);
  return (fn)f;
}
int main(int argc,char**argv) {
 if(argc!=5)return 64;
 for(int k=0;k<2;k++) {
  const char* op=k?"cos":"sin";
  fn f[4];for(int i=0;i<4;i++)f[i]=load(argv[i+1],op);
  for(int c=0;c<4;c++) {
   uint64_t seed=0x23df6a5151;
   for(int i=0;i<2048;i++){
     uint64_t r=next(&seed);bits b={.raw=(r&UINT64_C(0x000fffffffffffff))|UINT64_C(0x3ff0000000000000)};
     xs[i] = c==0?(b.x-1.5)*8:c==1?(b.x-1.5):c==2?(b.x-1.5)*0x1p-40:(b.x+1.0)*64.0;
   }
   uint64_t reference=0;
   for(int sample=-2;sample<31;sample++){
    int p[4]={0,1,2,3};
    for(int i=3;i>0;i--){int j=(int)(next(&seed)%(uint64_t)(i+1)),t=p[i];p[i]=p[j];p[j]=t;}
    for(int i=0;i<4;i++){
     fn run=f[p[i]];uint64_t z=0;
     uint64_t begin=ns();
     for(int r=0;r<128;r++)for(int j=0;j<2048;j++){bits b={.x=run(xs[j])};z+=b.raw;}
     uint64_t dt=ns()-begin;
     if(sample==-2&&i==0)reference=z;
     if(z!=reference)return 88;
     if(sample>=0)printf("%s,%d,%d,%d,%lu\n",op,c,sample,p[i],(unsigned long)dt);
    }
   }
  }
 }
}

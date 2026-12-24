#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
typedef union{double x;uint64_t b;} D;
typedef union{float x;uint32_t b;} F;
static void *owned(void*h,const char*path,const char*name) {
 Dl_info d;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&d)||stat(path,&a)||stat(d.dli_fname,&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)exit(66);
 return p;
}
int main(int c,char**v) {
 if(c!=2)return 64;
 void*h=dlopen(v[1],RTLD_NOW|RTLD_LOCAL);
 double(*d[2])(double)={(double(*)(double))owned(h,v[1],"log2"),(double(*)(double))owned(h,v[1],"log10")};
 float(*f[2])(float)={(float(*)(float))owned(h,v[1],"log2f"),(float(*)(float))owned(h,v[1],"log10f")};
 unsigned p,k,mode;uint64_t x;
 while(scanf("%u %u %u %"SCNx64,&p,&k,&mode,&x)==4){
  unsigned mx=0x1f80|(mode<<13),r;uint64_t bits;
  __asm__ volatile("fnclex; ldmxcsr %0"::"m"(mx):"memory");
  errno=191;
  if(p==32){F a={.b=(uint32_t)x},z={.x=f[k](a.x)};bits=z.b;}
  else{D a={.b=x},z={.x=d[k](a.x)};bits=z.b;}
  const int en=errno;
  __asm__ volatile("stmxcsr %0":"=m"(r)::"memory");
  printf("%016"PRIx64" %02x %d\n",bits,r&63,en);
 }
 return ferror(stdin)!=0;
}

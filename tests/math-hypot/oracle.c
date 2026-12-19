#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
typedef union {double x;uint64_t u;} D;
typedef union {float x;uint32_t u;} F;
static void *bind(void*h,const char*file,const char*name){
 Dl_info di;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&di)||stat(file,&a)||stat(di.dli_fname,&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)exit(67);
 return p;
}
int main(int c,char**v){
 if(c!=2)return 64;
 void*h=dlopen(v[1],RTLD_NOW|RTLD_LOCAL);
 double(*d)(double,double)=(double(*)(double,double))bind(h,v[1],"hypot");
 float(*f)(float,float)=(float(*)(float,float))bind(h,v[1],"hypotf");
 unsigned p,mode;uint64_t x,y;
 while(scanf("%u %u %"SCNx64" %"SCNx64,&p,&mode,&x,&y)==4){
  unsigned mx=0x1f80|(mode<<13),result;uint64_t v;
  __asm__ volatile("fnclex; ldmxcsr %0"::"m"(mx):"memory");
  errno=177;
  if(p==32){F a={.u=(uint32_t)x},b={.u=(uint32_t)y},z={.x=f(a.x,b.x)};v=z.u;}
  else{D a={.u=x},b={.u=y},z={.x=d(a.x,b.x)};v=z.u;}
  const unsigned en=(unsigned)errno;
  __asm__ volatile("stmxcsr %0":"=m"(result)::"memory");
  printf("%016"PRIx64" %02x %u\n",v,result&63,en);
 }
 return ferror(stdin)!=0;
}

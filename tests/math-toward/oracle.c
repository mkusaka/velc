#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <inttypes.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
typedef union{double f;uint64_t b;} D;
typedef union{float f;uint32_t b;} F;
typedef union{long double f;struct{uint64_t m;uint16_t se;}b;} L;
static void *owned(void*h,const char*file,const char*name){
 Dl_info info;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&info)||stat(file,&a)||stat(info.dli_fname,&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)exit(67);
 return p;
}
int main(int c,char**v){
 if(c!=2)return 64;
 void*h=dlopen(v[1],RTLD_NOW|RTLD_LOCAL);
 if(!h)return 65;
 double(*d)(double,long double)=(double(*)(double,long double))owned(h,v[1],"nexttoward");
 float(*f)(float,long double)=(float(*)(float,long double))owned(h,v[1],"nexttowardf");
 if(!d||!f)return 66;
 unsigned p,se;uint64_t x,m;
 while(scanf("%u %"SCNx64" %"SCNx64" %x",&p,&x,&m,&se)==4){
  L y={.b={m,(uint16_t)se}};
  uint64_t r=p==64?((D){.f=d(((D){.b=x}).f,y.f)}).b:((F){.f=f(((F){.b=(uint32_t)x}).f,y.f)}).b;
  printf("%016"PRIx64"\n",r);
 }
 return ferror(stdin)!=0;
}

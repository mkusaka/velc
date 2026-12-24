#define _GNU_SOURCE 1
#include <dlfcn.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
typedef union {long double x;struct{uint64_t m;uint16_t se;}b;} B;
typedef long double(*Fn)(long double,long double);
static Fn bind(void*h,const char*file,const char*name){
 Dl_info di;struct stat a,b;void*p=h?dlsym(h,name):NULL;
 if(!p||!dladdr(p,&di)||stat(file,&a)||stat(di.dli_fname,&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)exit(67);
 return (Fn)p;
}
int main(int c,char**v){
 if(c!=2)return 64;
 void*h=dlopen(v[1],RTLD_NOW|RTLD_LOCAL);
 Fn f[]={bind(h,v[1],"nextafterl"),bind(h,v[1],"nexttowardl")};
 uint64_t xm,ym;unsigned xs,ys;
 while(scanf("%"SCNx64" %x %"SCNx64" %x",&xm,&xs,&ym,&ys)==4){
  B x={.b={xm,(uint16_t)xs}},y={.b={ym,(uint16_t)ys}};
  for(int k=0;k<2;k++){
   unsigned short sw;__asm__ volatile("fnclex":::"memory");
   B z={.x=f[k](x.x,y.x)};
   __asm__ volatile("fnstsw %0":"=m"(sw)::"memory");
   printf("%016"PRIx64" %04x %02x%s",z.b.m,z.b.se,sw&63u,k?"\n":" ");
  }
 }
 return ferror(stdin)!=0;
}

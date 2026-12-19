#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
typedef double (*E)(double);
typedef union {double x;uint64_t b;} F;
static E bind(const char *path,const char*name){
 void *h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
 E p=h?(E)dlsym(h,name):0; Dl_info i; struct stat a,b;
 if(!p||!dladdr((void*)p,&i)||stat(path,&a)||stat(i.dli_fname,&b)||
    a.st_dev!=b.st_dev||a.st_ino!=b.st_ino) exit(3);
 return p;
}
static void measure(E f,F x,unsigned mode) {
 unsigned mx=0x1f80|(mode<<13), got;
 unsigned short sw;
 __asm__ volatile("fnclex; ldmxcsr %0"::"m"(mx):"memory");
 errno=123;
 F out={.x=f(x.x)};
 int e=errno;
 __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(got),"=m"(sw)::"memory");
 printf(" %016llx:%x:%x:%d",(unsigned long long)out.b,got&63,sw&63,e);
}
int main(int argc,char**argv){
 if(argc!=4) return 2;
 E c=bind(argv[1],argv[3]),r=bind(argv[2],argv[3]); char line[128];
 while(fgets(line,sizeof line,stdin)){
    unsigned long long b;unsigned mode;
    if(sscanf(line,"%llx %u",&b,&mode)!=2||mode>3)return 4;
    F x={.b=b};
    printf("%016llx %u",b,mode);measure(c,x,mode);measure(r,x,mode);putchar('\n');
 }
}

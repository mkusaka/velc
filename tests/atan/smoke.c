#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include <errno.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int own(const void *p,const char *name){
 Dl_info info;
 struct stat actual,expected;
 return dladdr(p,&info)&&!stat(info.dli_fname,&actual)&&!stat(name,&expected)&&
        actual.st_dev==expected.st_dev&&actual.st_ino==expected.st_ino;
}
#endif
static double dbl(uint64_t u){double d;memcpy(&d,&u,8);return d;}
static uint64_t raw(double d){uint64_t u;memcpy(&u,&d,8);return u;}
static uint64_t next(uint64_t s){s^=s<<13;s^=s>>7;s^=s<<17;return s;}
static void run(uint64_t y,uint64_t x,int binary,unsigned start){
 unsigned mx; unsigned short x87;
 errno=719;
 __asm__ volatile("fnclex; ldmxcsr %0"::"m"(start));
 volatile double a=dbl(y), b=dbl(x);
 double out=binary?atan2(a,b):atan(a);
 __asm__ volatile("fnstsw %1; stmxcsr %0":"=m"(mx),"=m"(x87));
 printf("%u:%d:%016llx:%016llx:%016llx:%d:%02x:%02x\n",(start>>13)&3,binary,(unsigned long long)y,(unsigned long long)x,(unsigned long long)raw(out),errno,mx&63,x87&63);
}
int main(int argc,char **argv){
#ifdef OWNER
 if(argc!=2||!own((const void *)atan,argv[1])||!own((const void *)atan2,argv[1]))return 31;
#else
 (void)argc;(void)argv;
#endif
 uint64_t vals[]={0,1,2,0xfffffffffffffULL,0x10000000000000ULL,0x3e40000000000000ULL,0x3fdc000000000000ULL,0x3fe6000000000000ULL,0x3ff0000000000000ULL,0x3ff3000000000000ULL,0x4003800000000000ULL,0x4410000000000000ULL,0x7fefffffffffffffULL,0x7ff0000000000000ULL,0x7ff8000000000051ULL,0x7ff0000000000074ULL};
 unsigned mx;unsigned short cw;__asm__ volatile("stmxcsr %0;fnstcw %1":"=m"(mx),"=m"(cw));uint64_t state=0x81eb8abf64f12310ULL;
 for(unsigned mode=0;mode<4;mode++){
  unsigned setting=(mx&~0xe07fu)|0x1f80u|(mode<<13);
  unsigned short control=(unsigned short)((cw&~0xc00u)|(mode<<10));
  __asm__ volatile("fldcw %0"::"m"(control));
  for(unsigned j=0;j<sizeof vals/sizeof *vals;j++){
   for(unsigned signs=0;signs<4;signs++){
    uint64_t y=vals[j]|((uint64_t)(signs&1)<<63);
    run(y,0,0,setting);
    if(vals[j]>1&&vals[j]<0x7ff0000000000000ULL)run(y-1,0,0,setting);
    for(unsigned i=0;i<sizeof vals/sizeof *vals;i++)run(y,vals[i]|((uint64_t)(signs/2)<<63),1,setting);
   }
  }
  for(unsigned j=0;j<20000;j++){
    state=next(state);uint64_t y=state;state=next(state);
    run(y,state,j&1,setting|((j&8)?4u:0u));
  }
 }
 __asm__ volatile("ldmxcsr %0; fldcw %1"::"m"(mx),"m"(cw));
 return 0;
}

#define _GNU_SOURCE
#ifdef DYNAMIC
#include <dlfcn.h>
#include <sys/stat.h>
#endif
#include <errno.h>
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
static double (*volatile native_pow)(double,double)=pow;
static uint64_t seed=0x746b515f2a9fcf95ULL;
static uint64_t rng(void){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;}
static double val(uint64_t x){double d;memcpy(&d,&x,8);return d;}
static uint64_t bits(double d){uint64_t x;memcpy(&x,&d,8);return x;}
static int probe(uint64_t a,uint64_t b,unsigned sticky){
 if(feclearexcept(FE_ALL_EXCEPT))return 98;
 if(sticky && feraiseexcept(FE_DIVBYZERO))return 97;
 errno=177;
 double z=native_pow(val(a),val(b));
 int en=errno,f=fetestexcept(FE_ALL_EXCEPT);
 unsigned mx; unsigned short sw; __asm__ volatile("stmxcsr %0; fnstsw %1":"=m"(mx),"=a"(sw)); uint64_t row[]={a,b,bits(z),(unsigned)f,(unsigned)en,mx,sw&63u};
 if(fwrite(row,sizeof(row),1,stdout)!=1)return 96;
 return 0;
}
int main(int argc,char **argv){
#ifdef DYNAMIC
 if(argc!=2)return 60;
 void*p=dlsym(RTLD_DEFAULT,"pow");
 struct stat a,b; Dl_info di;
 if(!p||!dladdr(p,&di)||stat(di.dli_fname,&a)||stat(argv[1],&b)||a.st_ino!=b.st_ino||a.st_dev!=b.st_dev)return 61;
 native_pow=(double(*)(double,double))p;
#else
 (void)argc;(void)argv;
#endif
 unsigned initial; __asm__ volatile("stmxcsr %0":"=m"(initial));

 const uint64_t edge[]={
  0,1,2,0x000fffffffffffffULL,0x0010000000000000ULL,0x0010000000000001ULL,
  0x3bd0000000000000ULL,0x3be0000000000000ULL,0x3fe0000000000000ULL,
  0x3fefffffffffffffULL,0x3ff0000000000000ULL,0x3ff0000000000001ULL,0x3ff8000000000000ULL,
  0x4000000000000000ULL,0x4008000000000000ULL,0x4090000000000000ULL,0x4090cc0000000000ULL,
  0x432fffffffffffffULL,0x4330000000000001ULL,0x4340000000000000ULL,0x43e0000000000000ULL,
  0x7fefffffffffffffULL,0x7ff0000000000000ULL,0x7ff0000000000001ULL,0x7ff8123456789abcULL};
 for (unsigned hw=0;hw<4;hw++) {
 unsigned ctrl=(initial&~0x8040u)|((hw&1u)<<6)|((hw&2u)<<14);
 __asm__ volatile("ldmxcsr %0"::"m"(ctrl));
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 for(unsigned k=0;k<4;k++){
  if(fesetround(modes[k])) return 99;
  seed=0x746b515f2a9fcf95ULL;
  for(unsigned i=0;i<sizeof(edge)/8;i++)for(unsigned j=0;j<sizeof(edge)/8;j++)for(unsigned s=0;s<4;s++){
   int r=probe(edge[i]|((uint64_t)(s&1)<<63),edge[j]|((uint64_t)(s>>1)<<63),(i+j)&1);if(r)return r;
  }
  for(unsigned i=0;i<30000;i++){
   uint64_t x=rng(),y=rng();
   if(i%4==1) {x=(x&0x800fffffffffffffULL)|0x3ff0000000000000ULL;y=(y&0x800fffffffffffffULL)|0x4050000000000000ULL;}
   if(i%4==2) {x=(x&0xfffffffffffffULL)|0x3fe0000000000000ULL;y=bits((double)(int)(y%3300)-1650.0);}
   if(i%4==3) {x=(x&0xfffffffffffffULL)|0x3ff0000000000000ULL;y=(y&0x800fffffffffffffULL)|0x3fd0000000000000ULL;}
   int r=probe(x,y,(i>>1)&1);if(r)return r;
  }
 }
 }
 __asm__ volatile("ldmxcsr %0"::"m"(initial));
 return 54;
}

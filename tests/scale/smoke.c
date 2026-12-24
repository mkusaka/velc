#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#ifdef OWNER
static int owner(const void *p,const char *name){
 Dl_info info;struct stat a,b;
 return dladdr(p,&info)&&!stat(info.dli_fname,&a)&&!stat(name,&b)&&a.st_ino==b.st_ino&&a.st_dev==b.st_dev;
}
#endif
struct bin80{uint64_t sig;uint16_t exp;};
static long double ext(struct bin80 x){
 long double d; unsigned char image[16]={0};
 memcpy(image,&x.sig,8);memcpy(image+8,&x.exp,2);memcpy(&d,image,sizeof d);
 return d;
}
static struct bin80 raw(long double d){
 struct bin80 p;unsigned char image[16];
 memcpy(image,&d,sizeof d);memcpy(&p.sig,image,8);memcpy(&p.exp,image+8,2);return p;
}
static uint64_t next(uint64_t n){n^=n<<13;n^=n>>7;n^=n<<17;return n;}
static double dbl(uint64_t u){double d;memcpy(&d,&u,8);return d;}
static void pair(struct bin80 a,struct bin80 b,long scale,unsigned mode,unsigned mx,int type){
 unsigned short s;unsigned m;
 errno=719;
 volatile long double x=ext(a),y=ext(b);
 __asm__ volatile("fnclex; ldmxcsr %0"::"m"(mx));
 if(type==0||type==1||type==4){
  volatile long double out=type==4?ldexpl(x,(int)scale):type?scalblnl(x,scale):scalbnl(x,(int)scale);
  __asm__ volatile("fnstsw %0; stmxcsr %1":"=m"(s),"=m"(m));
  struct bin80 result=raw(out);
  printf("%u:%d:%016llx:%04x:%02x:%02x:%d\n",mode,type,(unsigned long long)result.sig,result.exp,s&63,m&63,errno);
 }else if(type==2){
  volatile long double out=copysignl(x,y);
  __asm__ volatile("fnstsw %0; stmxcsr %1":"=m"(s),"=m"(m));
  struct bin80 result=raw(out);
  printf("%u:%d:%016llx:%04x:%02x:%02x:%d\n",mode,type,(unsigned long long)result.sig,result.exp,s&63,m&63,errno);
 }else{
  int sign=__signbitl(x),kind=__fpclassifyl(x);
  __asm__ volatile("fnstsw %0; stmxcsr %1":"=m"(s),"=m"(m));
  printf("%u:%d:%d:%d:%02x:%02x:%d\n",mode,type,sign,kind,s&63,m&63,errno);
 }
}
static void narrow(uint64_t a,long scale,unsigned mode,unsigned start,int type){
 unsigned short s;unsigned m;
 errno=719;
 volatile double x=dbl(a),out;
 __asm__ volatile("fnclex; ldmxcsr %0"::"m"(start));
 switch(type){case 0:out=scalbn(x,(int)scale);break;case 1:out=scalbln(x,scale);break;default:out=ldexp(x,(int)scale);}
 __asm__ volatile("fnstsw %0; stmxcsr %1":"=m"(s),"=m"(m));double d=out;uint64_t u;memcpy(&u,&d,8);
 printf("%u:%d:%016llx:%02x:%02x:%d\n",mode,type,(unsigned long long)u,s&63,m&63,errno);
}
int main(int argc,char **argv){
#ifdef OWNER
 if(argc!=2||!owner((const void*)scalbn,argv[1])||!owner((const void*)scalbnl,argv[1])||
    !owner((const void*)copysignl,argv[1])||!owner((const void*)__signbitl,argv[1])||!owner((const void*)__fpclassifyl,argv[1])||!owner((const void*)ldexp,argv[1])||!owner((const void*)ldexpl,argv[1])||!owner((const void*)scalbln,argv[1])||!owner((const void*)scalblnl,argv[1]))return 31;
#else
 (void)argc;(void)argv;
#endif
 const long exps[]={-9223372036854775807L,-2147483648L,-52000,-32765,-16383,-16382,-1023,-1022,-64,-1,0,1,52,1023,1024,16382,16383,16384,32765,73000,2147483647L,9223372036854775807L};
 const struct bin80 ext_cases[]={
 {0,0},{1,0},{0x7fffffffffffffffULL,0},{0x8000000000000000ULL,0},
 {0x8000000000000000ULL,1},{0x8000000000000000ULL,0x3fff},
 {0x9000000000000000ULL,0x3fff},{0xffffffffffffffffULL,0x7ffe},
 {0x8000000000000000ULL,0x7fff},{0xc000000000000010ULL,0x7fff},{0x8000000000000010ULL,0x7fff},
 {1,0x5000},{1,0x7fff}
 };
 const uint64_t dbl_cases[]={0,1,0xfffffffffffffULL,0x10000000000000ULL,0x3ff0123456789000ULL,0x7fefffffffffffffULL,0x7ff0000000000000ULL,0x7ff8000000000051ULL,0x7ff0000000000066ULL};
 unsigned mx;unsigned short cw;__asm__ volatile("stmxcsr %0; fnstcw %1":"=m"(mx),"=m"(cw));
 uint64_t state=0x932de148bd6288a1ULL;
 for(unsigned mode=0;mode<4;mode++){
  unsigned setting=(mx&~0xe07fu)|0x1f80u|(mode<<13);
  unsigned short control=(unsigned short)((cw&~0xf00u)|0x33fu|(mode<<10));
  __asm__ volatile("fldcw %0"::"m"(control));
  for(unsigned i=0;i<sizeof ext_cases/sizeof *ext_cases;i++)for(unsigned sign=0;sign<2;sign++)
   for(unsigned j=0;j<sizeof exps/sizeof *exps;j++){
    struct bin80 a=ext_cases[i],b=ext_cases[(i+j)% (sizeof ext_cases/sizeof *ext_cases)];a.exp|=sign<<15;b.exp|=(sign^1u)<<15;
    pair(a,b,exps[j],mode,setting,j%5);
   }
  for(unsigned i=0;i<sizeof dbl_cases/sizeof *dbl_cases;i++)for(unsigned sign=0;sign<2;sign++)
   for(unsigned j=0;j<sizeof exps/sizeof *exps;j++)narrow(dbl_cases[i]|((uint64_t)sign<<63),exps[j],mode,setting,j%3);
  for(unsigned i=0;i<12000;i++){
   state=next(state);struct bin80 a={state|0x8000000000000000ULL,(uint16_t)(state>>38)};
   state=next(state);struct bin80 b={state,(uint16_t)(state>>30)};
   long n=(long)(state%68000)-34000;
   if(i&1u)pair(a,b,n,mode,setting,(i>>1)%5u);else narrow(state,n,mode,setting,i%3);
  }
 }
 __asm__ volatile("fnclex; fldcw %0; ldmxcsr %1"::"m"(cw),"m"(mx));
 return 0;
}

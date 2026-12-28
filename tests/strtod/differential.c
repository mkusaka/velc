#define _GNU_SOURCE
#include <stdlib.h>
#include <locale.h>
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
#include <stddef.h>
#include <fenv.h>
#include "hex-once.h"
static uint64_t buf[4096];static unsigned used;
static void flush(void){size_t n=used*sizeof *buf;char *p=(char*)buf;while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(18);p+=k;n-=(size_t)k;}used=0;}
static void out(uint64_t x){buf[used++]=x;if(used==4096)flush();}
static unsigned length(const char *s){unsigned n=0;while(s[n])n++;return n;}
static void round_mode(unsigned mode){
 unsigned short cw;unsigned sw;
 asm volatile("fnstcw %0":"=m"(cw)); asm volatile("stmxcsr %0":"=m"(sw));
 cw=(unsigned short)((cw&~0xc00u)|(mode<<10));sw=(sw&~0x6000u)|(mode<<13);
 asm volatile("fldcw %0"::"m"(cw));asm volatile("ldmxcsr %0"::"m"(sw));
}
static void test(const char *s){
 for(unsigned i=0;i<=length(s);i++)out((unsigned char)s[i]);
 for(unsigned f=0;f<4;f++){
  round_mode(f);
  char *p;feclearexcept(FE_ALL_EXCEPT);errno=79;
  union {double f;uint64_t u;} a={.f=strtod(s,&p)};
  out(a.u);out((uint64_t)(p-s));out((uint64_t)errno);out((uint64_t)fetestexcept(FE_ALL_EXCEPT));
  feclearexcept(FE_ALL_EXCEPT);errno=79;
  union {float f;uint32_t u;} b={.f=strtof(s,&p)};
  out(b.u);out((uint64_t)(p-s));out((uint64_t)errno);out((uint64_t)fetestexcept(FE_ALL_EXCEPT));
 }
}
#ifndef VELC_INPUT_SEED
#define VELC_INPUT_SEED 274398325u
#endif
static uint32_t rng=VELC_INPUT_SEED;
static unsigned rn(unsigned n){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng%n;}
static unsigned emit(char *s,unsigned v){char rev[12];unsigned i=0;do{rev[i++]=(char)('0'+v%10);v/=10;}while(v);for(unsigned j=0;j<i;j++)s[j]=rev[i-1-j];return i;}
static long kern(long no,long a,long b,long c,long d,long e,long f){
 register long r10 asm("r10")=d,r8 asm("r8")=e,r9 asm("r9")=f;
 asm volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
#include "edges.h"
int main(void){
 const char *v[]={"","    ","+","-","- 0","0","-0","+0","0e99","0e-99","1e","1e+","1e-","1e-0","1e+2000","-1e+2000","1e-2000","-1e-2000","0.","-.","1.","1.2",".1","0.1","0.0001",".5",".995","42foo","-123.456e78","1.7976931348623157e308","1.7976931348623158e308","1.7976931348623159e308","2.2250738585072014e-308","2.2250738585072013e-308","5e-324","4e-324","1e-324","2.4703282292062327e-324","2.4703282292062328e-324","3.4028234663852886e38","3.4028235677973366e38","1.1754943508222875e-38","1.401298464324817e-45","7.006492321624085e-46","9007199254740993","9007199254740995","0x","0x.","0x.p1","0x0.0","0x1p","0x1p-","0x.1","-0x1p-1074","0x1p-1075","-0x1p-1075","-0x1p-150","0x1.1p-1075","0x1p-1200","0x1p-149","0x1p-150","0x1p-150","0x1.fffffffffffffp1023","0x1.fffffffffffff8p1023","0x1p1024","0x1.fffffep127","0x1.ffffffp127","0x1p128","0x1ffffff0f","-0x1ffffff0f","0x1.ffffff0fp-126","0x1.ffffff0fp127","0xa0000001a","inf","-Infinity","Infini","in","nan","-nan","nan(abc_99)z","nan()","nan(foo-9)","nan(foo", " \t NAN(101)", "\xff"};
 long mem=kern(9,0,12288,0,0x22,-1,0);
 if(mem<0||kern(10,mem+4096,4096,3,0,0,0))return 15;
 char *end=(char*)(mem+8192);
 for(unsigned i=0;i<sizeof v/sizeof*v;i++){
   unsigned n=length(v[i]);char *s=end-1-n;for(unsigned j=0;j<=n;j++)s[j]=v[i][j];test(s);
 }
 for(unsigned i=0;i<16000;i++){
   char s[180];unsigned n=0,hex=i%4==0;
   if((hex?(i&4):(i&1)))s[n++]='-';
   if(hex){s[n++]='0';s[n++]='x';}
   unsigned len=1+rn(80),pos=rn(len+1);
   for(unsigned j=0;j<len;j++){
       if(j==pos)s[n++]='.';
       s[n++]="0123456789abcdef"[rn(hex?16:10)];
   }
   s[n++]=hex?'p':'e';s[n++]=rn(2)?'-':'+';
   n+=emit(s+n,rn(hex?1400:440));s[n]=0;test(s);
 }
 for(unsigned i=0;i<sizeof edges/sizeof*edges;i++){unsigned n=length(edges[i]);if(n>3900)return 21;char *s=end-1-n;for(unsigned j=0;j<=n;j++)s[j]=edges[i][j];test(s);}
 locale_t loc=newlocale(LC_ALL_MASK,"C",NULL);
 if(!loc)return 22;
 for(unsigned f=0;f<4;f++){
  const char *s="-0x1.e32f98p6?";char *a,*b;
  round_mode(f);errno=72;
  union{double f;uint64_t u;} x={.f=strtod(s,&a)}, y={.f=strtod_l(s,&b,loc)};
  if(x.u!=y.u||a!=b||errno!=72)return 23;
  union{float f;uint32_t u;} u={.f=strtof(s,&a)}, v={.f=strtof_l(s,&b,loc)};
  if(u.u!=v.u||a!=b||errno!=72)return 24;
 }
 freelocale(loc);
 flush();return 0;
}

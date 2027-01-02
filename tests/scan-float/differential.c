#define _GNU_SOURCE
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <fenv.h>
#include <errno.h>
#include <sys/mman.h>
#include <unistd.h>
static int scan(const char *s, const char *f, ...) {
  va_list ap;
  va_start(ap, f);
  int r=vsscanf(s,f,ap);
  va_end(ap);
  return r;
}
int main(void) {
  static const char *input[]={
#ifdef __x86_64__
#include "guards.h"
#endif
    "", " ", "0", "123", "+", ".", "-.", " \\xyz", "20e", "20E+", "20e-x", "20e+-", "1e1+", "23.2x", "1..1", " 1.25 ",
    "0x", "0x.", "0xP0", "0x1p", "0x1p-", "0x1p8", "0x1e", "0x.2", "0xa.fe+", "0x1p+500000", "-0x1p-500000", "-0x1p-149", "0x3p-1075", "1e999999", "-1e-999999",
    "1e-40", "1e-320", "-0.0000", "1.00000001", "1.00000000000000001", "0x1.000001p0", "0x1.00000000000008p0", "1.1754942e-38", "3.4028236e38", "1.7976931348623159e308",
    "7.0064923216240853546186479164495806563e-46", "7.0064923216240853546186479164495806565e-46",
    "9999999999999999999e-328", "9999999999999999999e-56", "0003.00e+3",
    "Inf", "i", "in", "inf!", "infi", "infinit", "infinitY?", "-INF", "+InFiN", "-iNfInItY!", "-nAn(Ab_9)!", "NaN",
    "0x1p128", "-0x1p128", "0x1.000001p128", "0x1.0000001p128", "0x1p1024", "0x0.8p1025",
    "1.7014118346046923e38", "3.40282366920938463463374607431768211456e38", "340282366920938463463374607431768211456", "0x1p-151", "0x3p-152", "0x1p-1077",
    "0x1p9999", "0x1p18000", "1e4932", "1e5000", "1e-4932", "0x1p-18000", "n", "na", "nan(?)", "NaN()", "NaN(a_09)", "-NaN(", "-nan(Ab\344)",
    /* More than 24 bits: whether musl rounds an item that is not stored depends on its digits. */
    "16777217", "-00087905853", "99999999", "100000001", "123456789", "300000300", "999999990", "1677721700", "16777217.0", "16777217.5",
    "-.90993e9", ".924008420e9", ".924008421e9", "16777217000e-3", "16777217e1", "16777217e2", "0x1000001"};
  static const char *fmt[][3]={{"%f%n","%lf%n","%*f%n"},{"%1e%n","%1le%n","%*1e%n"},{"%2A%n","%2lA%n","%*2A%n"},
    {"%3g%n","%3lg%n","%*3g%n"},{"%4G%n","%4lG%n","%*4G%n"},{"%5E%n","%5lE%n","%*5E%n"},
    {"%6a%n","%6la%n","%*6a%n"},{"%7F%n","%7lF%n","%*7F%n"},{"%9f%n","%9lf%n","%*9lf%n"},{"%a%n","%la%n","%*la%n"}};
  static const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
  const size_t page=4096;
  char *p=mmap(0, 2*page, PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
  if(p==MAP_FAILED || mprotect(p+page,page,PROT_NONE)) return 1;
#ifdef __x86_64__
  /* Exactly 1 + 2^-53 until significant digit 817 breaks the tie. */
  char tail[823]="1.00000000000000011102230246251565404236316680908203125";
  size_t len=strlen(tail);
  memset(tail+len,'0',817-len);
  strcpy(tail+817,"1e+1!");
  static const struct { const char *fmt; int used; double value; } cuts[]={
    {"%816lf%n",816,1}, {"%817lf%n",817,1}, {"%818lf%n",818,0x1.0000000000001p0},
    {"%819lf%n",-1,-1}, {"%820lf%n",-1,-1}, {"%821lf%n",821,0x1.4000000000001p3}
  };
  if(fesetround(FE_TONEAREST)) return 2;
  for(size_t i=0;i<sizeof(cuts)/sizeof(*cuts);i++) {
    int used=-1;
    double x=-1;
    int r=scan(tail,cuts[i].fmt,&x,&used);
    if(r!=(cuts[i].used>=0) || used!=cuts[i].used || x!=cuts[i].value) return 5;
  }
#endif
  for(size_t m=0;m<sizeof(modes)/sizeof(*modes);m++) for(size_t k=0;k<sizeof(input)/sizeof(*input);k++) {
    char *s=p+page-1-strlen(input[k]); memcpy(s,input[k],strlen(input[k])+1);
    for(size_t j=0;j<sizeof(fmt)/sizeof(*fmt);j++) for(int z=0;z<3;z++){
      union { double d; float f; uint64_t b;} val;
      val.b=0x1234567890abcdefULL;
      if(fesetround(modes[m]) || feclearexcept(FE_ALL_EXCEPT)) return 2;
      errno=91;
      int used=-7,r;
      if(z==0) r=scan(s,fmt[j][z],&val.f,&used);
      else if(z==1) r=scan(s,fmt[j][z],&val.d,&used);
      else r=scan(s,fmt[j][z],&used);
      const int flags=fetestexcept(FE_ALL_EXCEPT),e=errno;
#ifdef __x86_64__
      if(k<3 && m==0 && j==0 && z==1) {
        uint64_t want=UINT64_C(0x8000000000000001)+(k==2);
        if(r!=1 || used!=(int)strlen(s) || val.b!=want || e!=91 || flags!=FE_INEXACT) return 4;
      }
#endif
      struct Record { int row,mode,width,kind,r,used,e,flags;uint64_t bits;} record={(int)k,(int)m,(int)j,z,r,used,e,flags,val.b};
      if (write(1,&record,sizeof(record))!=(ssize_t)sizeof(record)) return 3;
    }
  }
}

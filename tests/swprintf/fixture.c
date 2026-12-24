#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <wchar.h>
#include <sys/mman.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <fenv.h>
#include <limits.h>
#include <locale.h>
#include <stdarg.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int b,int n){if(!b){fprintf(stderr,"assert %d errno %d\n",n,errno);exit(n);}}
static int v(wchar_t *d,size_t n,const wchar_t *f,...){va_list ap;va_start(ap,f);int r=vswprintf(d,n,f,ap);va_end(ap);return r;}
static void row(const char *label,int r,int e,wchar_t *d,size_t n){
 printf("%s:%d:%d",label,r,e);
 for(size_t i=0;i<n;i++)printf(":%08x",(unsigned)d[i]);
 puts("");
}
static void ready(wchar_t *b,size_t n){for(size_t i=0;i<n;i++)b[i]=0x12345;}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((void*)swprintf,argv[1])&&owned((void*)vswprintf,argv[1]),30);
#else
 (void)argv;(void)argc;
#endif
 ck(sizeof(wchar_t)==4&&(wchar_t)-1<0,31);
 wchar_t b[64];
 for(int locale=0;locale<2;locale++){
  ck(!!setlocale(LC_ALL,locale?"C.UTF-8":"C"),32);
  ready(b,64);errno=67;int n=swprintf(b,0,L"dummy %d",5);row("zero",n,errno,b,3);
  ready(b,64);errno=67;n=swprintf(b,1,L"%d",5);row("one",n,errno,b,3);
  ready(b,64);errno=67;n=v(b,6,L"%*.*s",6,2,"A\xc3\x80!");row("truncate",n,errno,b,9);
  ready(b,64);errno=67;n=swprintf(b,64,L"[%s][%ls][%c][%lc]", "A\xc3\x80!",L"xy",'z',(wint_t)'Z');row("both",n,errno,b,24);
  ready(b,64);errno=67;n=swprintf(b,64,L"%c",(int)0xc3);row("btowc",n,errno,b,4);
  ready(b,64);errno=67;n=swprintf(b,64,L"%lc",(wint_t)-1);row("negative-wchar",n,errno,b,3);
  ready(b,64);errno=67;n=swprintf(b,64,L"%4.1s","\xf0\x9f\x98\x80!");row("supplementary",n,errno,b,8);
  ready(b,64);errno=67;n=swprintf(b,64,L"%lc",(wint_t)0xd800);row("surrogate",n,errno,b,3);
  ready(b,64);errno=67;n=swprintf(b,64,L"X[%s]", "\xff");row("bad-sequence",n,errno,b,8);
  ready(b,64);errno=67;n=swprintf(b,64,L"X[%.1s]", "Z\xff");row("prec-byte",n,errno,b,8);
  ready(b,64);errno=67;n=swprintf(b,64,L"X[%.1ls]", (const wchar_t[]){L'Z',(wchar_t)-1,0});row("prec-wide",n,errno,b,8);
  ready(b,64);errno=67;n=swprintf(b,64,L"%lcX",(wint_t)0);row("embedded-NUL",n,errno,b,5);
  ready(b,64);errno=67;n=v(b,6,L"%8.4d%%:%hhd", -19, 257);row("trunc-numeric",n,errno,b,8);
  short h=91;long l=91;int i=91;
  ready(b,64);errno=67;n=swprintf(b,5,L"%s%hn:%ln:%n","abcdef",&h,&l,&i);row("trunc-count",n,errno,b,8);
  printf("count:%d:%ld:%d\n",h,l,i);
  ready(b,64);errno=67;n=swprintf(b,64,L"%.3s",(char*)NULL);row("null-narrow",n,errno,b,8);
  ready(b,64);errno=EINVAL;n=swprintf(b,64,L"[%m][%.2S][%C]",L"wider",(wint_t)'W');row("extensions",n,errno,b,35);
  ready(b,64);errno=67;n=swprintf(b,64,L"%hhu:%zu",259,(size_t)789);row("abi-width",n,errno,b,31);
 }
 // Real object and NULL pointers, only valid pointer formats. No prefix-
 // free pointer with a trailing directive: its pinned count underflows.
 int real=29;
 const wchar_t *ptrs[]={L"%p",L"%20p",L"ABC%p",L"[%p]",L"label[%p]:%d"};
 for(int variant=0;variant<2;variant++)for(size_t j=0;j<sizeof ptrs/sizeof *ptrs;j++)
  for(size_t cap=1;cap<=4;cap++){
   ready(b,64);errno=67;
   int n=swprintf(b,cap,ptrs[j],variant?(void*)&real:(void*)NULL,7);
   row("pointer-policy",n,errno,b,9);
  }
 int pos=-1;ready(b,64);errno=67;
 int pn=swprintf(b,64,L"ABC%p%n!",(void*)&real,&pos);row("pointer-count",pn,errno,b,8);
 printf("pointer-n:%d\n",pos);
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 const double vals[]={0.0,-0.0,1.25,1999.9375,0x1p-1074,0x1.23456789abcp+400,-0.10000000000000001,0x1.58p12};
 for(size_t i=0;i<sizeof modes/sizeof *modes;i++){
  ck(fesetround(modes[i])==0,33);
  for(size_t j=0;j<sizeof vals/sizeof *vals;j++){
   ready(b,64);errno=67;int n=swprintf(b,64,L"%-#20.6g|%+013.2f|%#.3a",vals[j],vals[j],vals[j]);
   row("fp",n,errno,b,64);
  }
 }
 ck(!fesetround(FE_TONEAREST),34);
 long page=sysconf(_SC_PAGESIZE);ck(page>8,35);
 char *p=mmap(NULL,(size_t)page*2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 ck(p!=MAP_FAILED&&!mprotect(p+page,(size_t)page,PROT_NONE),36);
 p[page-2]=(char)0xc3;p[page-1]=(char)0x80;
 ready(b,64);int n=swprintf(b,64,L"[%.1s]",p+page-2);ck(n==3&&b[1]==0xc0,37);
 wchar_t *edge=(void*)(p+page-sizeof(wchar_t));*edge=L'Q';
 ready(b,64);n=swprintf(b,64,L"[%.1ls]",edge);ck(n==3&&b[1]==L'Q',40);
 ck(!munmap(p,(size_t)page*2),38);
 ready(b,64);errno=67;n=swprintf(b,64,L"%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f",9,1.0,8,2.0,7,3.0,6,4.0,5,5.0,4,6.0,3,7.0,2,8.0,1,9.0);
 row("spill",n,errno,b,23);
#ifndef OWNER
 if(argc>1){
  ready(b,64);errno=0;
  ck(swprintf(b,64,L"%Q",1.0L)==-1&&errno==EINVAL&&b[0]==0,39);
  // Deliberately not executed against musl: its negative count is
  // fed into an overflowing signed subtraction on the continuation.
  ready(b,64);errno=0;
  ck(swprintf(b,64,L"%p!",(void*)&real)==-1&&errno==EINVAL&&b[0]==0,41);
 }
#endif
 return 0;
}

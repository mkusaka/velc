#define _GNU_SOURCE
#include <locale.h>
#include <wchar.h>
#include <stdlib.h>
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
#include <inttypes.h>
#include <stddef.h>
_Static_assert(sizeof(mbstate_t)==8 && _Alignof(mbstate_t)==4,"musl mbstate ABI");
static uint64_t buf[4096],count;static unsigned used;
static void flush(void){size_t n=used*sizeof *buf;char*p=(char*)buf;while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(19);p+=k;n-=(size_t)k;}used=0;}
static void out(uint64_t x){buf[used++]=x;if(used==4096)flush();}
static void str(const char*s){if(!s)_exit(13);while(*s)out((unsigned char)*s++);out(0);}
static unsigned encode(char*s,uint32_t c){
 if(c<=127){s[0]=(char)c;return 1;}
 if(c<=2047){s[0]=(char)(0xc0|(c>>6));s[1]=(char)(0x80|(c&63));return 2;}
 if(c<=65535){s[0]=(char)(0xe0|(c>>12));s[1]=(char)(0x80|((c>>6)&63));s[2]=(char)(0x80|(c&63));return 3;}
 s[0]=(char)(0xf0|(c>>18));s[1]=(char)(0x80|((c>>12)&63));s[2]=(char)(0x80|((c>>6)&63));s[3]=(char)(0x80|(c&63));return 4;
}
static void byteout(const char*b, unsigned n){for(unsigned i=0;i<n;i++)out((unsigned char)b[i]);}
static void wcharout(const wchar_t*b, unsigned n){for(unsigned i=0;i<n;i++)out((uint64_t)b[i]);}
static void scalar(uint32_t c){
 char in[4],b[4]={-47,-47,-47,-47};wchar_t v=0x333333;
 mbstate_t m={0};unsigned k=encode(in,c);
 errno=79;size_t r=wcrtomb(b,(wchar_t)c,&m);
 out(r);out((uint64_t)errno);byteout(b,4);count++;

 for(unsigned split=0;split<k;split++){
   m=(mbstate_t){0};v=0x333333;errno=79;r=mbrtowc(&v,in,split,&m);
   out(r);out((uint64_t)errno);out((uint64_t)mbsinit(&m));out((uint64_t)v);count++;
   errno=79;r=mbrtowc(&v,in+split,k-split,&m);
   out(r);out((uint64_t)errno);out((uint64_t)mbsinit(&m));out((uint64_t)v);count++;
 }
}
static void ascii(void){
 for(unsigned i=0;i<128;i++){
  char c=(char)i;mbstate_t m={0};wchar_t w=999;
  errno=79;
  if(mbrtowc(NULL,&c,1,&m)!=(size_t)(i!=0)||errno!=79||!mbsinit(&m))_exit(20);
  if(mbrtowc(&w,&c,0,&m)!=(size_t)-2||w!=999||!mbsinit(&m))_exit(21);
  if(mbrtowc(&w,NULL,0,&m)!=0||w!=999||!mbsinit(&m))_exit(22);
 }
}
static void invalid(const char *s,unsigned n){
 for(unsigned k=0;k<=n;k++){
  mbstate_t m={0};wchar_t v=0x449999;errno=99;size_t r=mbrtowc(&v,s,k,&m);
  out(r);out((uint64_t)errno);out((uint64_t)mbsinit(&m));out((uint64_t)v);count++;
  if(r==(size_t)-2&&n>k){errno=99;r=mbrtowc(&v,s+k,n-k,&m);out(r);out((uint64_t)errno);out((uint64_t)mbsinit(&m));out((uint64_t)v);count++;}
 }
}
static void bulk(const char*s,const wchar_t*w){
 for(unsigned n=0;n<14;n++){
  wchar_t ws[16];char bs[17];for(unsigned j=0;j<16;j++)ws[j]=0x4499;
  for(unsigned j=0;j<17;j++)bs[j]=-77;
  const char *in=s;const wchar_t *iw=w;
  mbstate_t m={0};errno=55;size_t r=mbsrtowcs(ws,&in,n,&m);
  out(r);out((uint64_t)errno);out(in?(uint64_t)(in-s):UINT64_MAX);out((uint64_t)mbsinit(&m));wcharout(ws,16);count++;
  errno=55;r=wcsrtombs(bs,&iw,n,&m);
  out(r);out((uint64_t)errno);out(iw?(uint64_t)(iw-w):UINT64_MAX);out((uint64_t)mbsinit(&m));byteout(bs,17);count++;
 }
 for(unsigned n=0;n<9;n++)for(unsigned cap=0;cap<7;cap++){
  wchar_t ws[8]={0};char bs[8]={0};const char *in=s;const wchar_t *iw=w;
  mbstate_t m={0};errno=55;size_t r=mbsnrtowcs(ws,&in,n,cap,&m);
  out(r);out((uint64_t)errno);out(in?(uint64_t)(in-s):UINT64_MAX);out((uint64_t)mbsinit(&m));wcharout(ws,8);count++;
  m=(mbstate_t){0};errno=55;r=wcsnrtombs(bs,&iw,n,cap,&m);
  out(r);out((uint64_t)errno);out(iw?(uint64_t)(iw-w):UINT64_MAX);out((uint64_t)mbsinit(&m));byteout(bs,8);count++;
 }
 const char *in=s;const wchar_t*iw=w;out(mbsrtowcs(NULL,&in,0,NULL));out(wcsrtombs(NULL,&iw,0,NULL));count+=2;
}
static long kern(long no,long a,long b,long c,long d,long e,long f){
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
int main(void){
 str(setlocale(LC_ALL,NULL));out(MB_CUR_MAX);
 str(setlocale(LC_ALL,"POSIX"));str(setlocale(LC_CTYPE,NULL));out(MB_CUR_MAX);
 ascii();
 for(unsigned i=0;i<256;i++){
   char c=(char)i,r[4]={0};wchar_t w=4494;mbstate_t s={0};
   errno=199;out(mbrtowc(&w,&c,1,&s));out((uint64_t)w);out((uint64_t)errno);
   out(wcrtomb(r,w,&s));byteout(r,4);count+=2;
 }
 bulk("A\xff" "z",L"A\xdf80z");
 str(setlocale(LC_CTYPE,"C.UTF-8"));str(setlocale(LC_ALL,NULL));out(MB_CUR_MAX);
 ascii();
 for(uint32_t c=0;c<=0x10ffff;c++)scalar(c);
 const char bad[][5]={{(char)0xc0,(char)0x80,0},{(char)0xe0,(char)0x9f,(char)0xbf,0},{(char)0xed,(char)0xa0,(char)0x80,0},
 {(char)0xf0,(char)0x8f,(char)0x80,(char)0x80,0},{(char)0xf4,(char)0x90,(char)0x80,(char)0x80,0},
 {(char)0xff,0},{(char)0xf5,0},{(char)0xf0,(char)0x9f,'A',0},{(char)0xf0,(char)0x9f,(char)0x95,'*',0}};
 long p=kern(9,0,12288,0,0x22,-1,0);
 if(p<0||kern(10,p+4096,4096,3,0,0,0))return 16;
 char *guard=(char*)(p+8192);
 // Counting must stop at the encoding error even without a following NUL.
 char *early=guard-3;early[0]='A';early[1]='B';early[2]=(char)0xff;
 errno=0;
 if(mbstowcs(NULL,early,0)!=(size_t)-1||errno!=EILSEQ)return 23;
 const char *next=early;mbstate_t state={0};errno=0;
 if(mbsrtowcs(NULL,&next,0,&state)!=(size_t)-1||errno!=EILSEQ||next!=early||!mbsinit(&state))return 24;
 for(unsigned j=0;j<sizeof bad/sizeof *bad;j++){
  unsigned n=0;while(bad[j][n])n++;n++;
  char *s=guard-n;for(unsigned k=0;k<n;k++)s[k]=bad[j][k];
  invalid(s,n);
 }
 bulk("Aé文💡Z",L"Aé文💡Z");
 bulk("AB\xf0\x9f",L"AB\xd800");
 str(setlocale(LC_ALL,"C"));out(MB_CUR_MAX);
 out(count);flush();return 0;
}

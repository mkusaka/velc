#define _GNU_SOURCE
#include <stdio.h>
#include <wchar.h>
#include <stdarg.h>
#include <locale.h>
#include <unistd.h>
#include <errno.h>
#include <fcntl.h>
#include <string.h>
#include <stdint.h>
#include <stdlib.h>
#include <fenv.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int b,int n){if(!b){fprintf(stderr,"failure %d errno %d\n",n,errno);exit(n);}}
static FILE *tmp(void){FILE*f=tmpfile();ck(!!f,20);return f;}
static int fv(FILE*f,const wchar_t*fmt,...){va_list a;va_start(a,fmt);int n=vfwprintf(f,fmt,a);va_end(a);return n;}
static int ov(const wchar_t*fmt,...){va_list a;va_start(a,fmt);int n=vwprintf(fmt,a);va_end(a);return n;}
static void payload(int fd){
 unsigned char b[192];ssize_t n=read(fd,b,sizeof b);ck(n>=0,21);
 for(ssize_t i=0;i<n;i++){fprintf(stderr,"%02x",b[i]);}fprintf(stderr,":%zd\n",n);
}
static void row(const char*label,FILE*f,int r,int e){
 int ferr=!!ferror(f);long pos=ftell(f);
 ck(fflush(f)==0,22);
 ck(lseek(fileno(f),0,SEEK_SET)==0,23);
 fprintf(stderr,"%s:%d:%d:%d:%d:%ld:",label,r,e,ferr,fwide(f,0),pos);
 payload(fileno(f));fclose(f);
}
static unsigned fpstatus(void){
 unsigned short status;unsigned int csr;
 __asm__ volatile("fnstsw %0; stmxcsr %1":"=a"(status),"=m"(csr));
 return (status&63u)|((csr&63u)<<8);
}
static void fpclear(void){
 unsigned int csr;
 __asm__ volatile("fnclex; stmxcsr %0":"=m"(csr));csr&=~63u;
 __asm__ volatile("ldmxcsr %0"::"m"(csr));
}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((void*)fwprintf,argv[1])&&owned((void*)vfwprintf,argv[1])&&
    owned((void*)wprintf,argv[1])&&owned((void*)vwprintf,argv[1]),30);
#else
 (void)argc;(void)argv;
#endif
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),31);
 FILE*f=tmp();ck(fwide(f,1)==1,32);ck(!!setlocale(LC_CTYPE,"C"),33);
 int count=-1;errno=67;
 int r=fv(f,L"[%-4.1s][%ls][%4lc]%n %% %04d\n","\xc3\x80!",L"Ω",(wint_t)0x1f600,&count,7);
 fprintf(stderr,"mixed-n:%d\n",count);row("mixed-frozen-utf8",f,r,errno);
 f=tmp();ck(fwide(f,1)==1,34);ck(!!setlocale(LC_CTYPE,"C.UTF-8"),35);
 errno=67;r=fwprintf(f,L"%c[%s]%C",0xc3,"\xc3\x80",(wint_t)0xdf80);row("frozen-c",f,r,errno);
 f=tmp();ck(fwide(f,1)==1,50);ck(!!setlocale(LC_CTYPE,"C"),51);
 errno=67;r=fwprintf(f,L"[%lc][%ls]",(wint_t)0x20ac,L"é");row("frozen-utf-output",f,r,errno);
 f=tmp();ck(fwide(f,1)==1,52);ck(!!setlocale(LC_CTYPE,"C.UTF-8"),53);
 errno=67;r=fwprintf(f,L"[%lc]",(wint_t)0xdfc3);row("frozen-c-output",f,r,errno);
 f=tmp();errno=67;r=fwprintf(f,L"A%lcZ",(wint_t)-1);row("bad-lc",f,r,errno);
 f=tmp();errno=67;r=fwprintf(f,L"A%sZ","\xc3!");row("bad-s",f,r,errno);
 f=tmp();errno=67;r=fwprintf(f,L"%lcZ",(wint_t)0);row("embedded-NUL",f,r,errno);
 f=tmp();errno=67;r=fwprintf(f,L"%#08x|%+*.*d|%.2s|%m",31,-8,4,-8,"abc");row("flags",f,r,errno);
 for(int i=0;i<4;i++){
  const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
  ck(!fesetround(modes[i]),36);
  f=tmp();errno=67;r=fwprintf(f,L"%.2f|%.7g|%.3A|%#.4e",1.125,1.23445678,0x1.23p-6,12345.0);row("rounding",f,r,errno);
 }
 ck(!fesetround(FE_TONEAREST),37);
 f=tmp();errno=67;r=fwprintf(f,L"%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f%d%.0f",9,1.0,8,2.0,7,3.0,6,4.0,5,5.0,4,6.0,3,7.0,2,8.0,1,9.0);
 row("gp-fp-spill",f,r,errno);
 int p[2];ck(!pipe(p),38);f=fdopen(p[1],"w");ck(f&&!setvbuf(f,NULL,_IONBF,0),39);
 ck(fcntl(p[1],F_SETFL,O_NONBLOCK)==0,40);
 char fill[4096]={0};ssize_t pending=0,k;
 while((k=write(p[1],fill,sizeof fill))>0){pending+=k;}ck(pending>=4096&&errno==EAGAIN,41);
 ck(read(p[0],fill,sizeof fill)==(ssize_t)sizeof fill,42);pending-=4096;
 ck(fwprintf(f,L"%8192s","X")==-1&&errno==EAGAIN&&ferror(f),43);
 while(pending>0){k=read(p[0],fill,(size_t)(pending<4096?pending:4096));ck(k>0,44);pending-=k;}
 k=read(p[0],fill,sizeof fill);ck(k>0,45);
 for(ssize_t i=0;i<k;i++){ck(fill[i]==' ',46);}
 fprintf(stderr,"partial:%zd:%d\n",k,!!ferror(f));
 errno=67;r=fwprintf(f,L"%lcX",(wint_t)0x20ac);
 fprintf(stderr,"recover:%d:%d:%d:",r,errno,!!ferror(f));ck(!fclose(f),47);payload(p[0]);close(p[0]);
 ck(!pipe(p)&&dup2(p[1],1)==1,48);close(p[1]);
 errno=67;r=wprintf(L"%lc",(wint_t)0xc0);fprintf(stderr,"stdout:%d:%d:",r,errno);
 r=ov(L"%ls",L"!");fprintf(stderr,"%d:",r);ck(!fflush(stdout)&&!close(1),49);payload(p[0]);close(p[0]);
 ck(!pipe(p),54);close(p[1]);f=fdopen(p[0],"r");ck(!!f,55);
 errno=67;count=-1;r=fwprintf(f,L"%n",&count);
 fprintf(stderr,"read-only-empty:%d:%d:%d:%d\n",r,count,errno,!!ferror(f));
 errno=67;r=fwprintf(f,L"%d",17);
 fprintf(stderr,"read-only-numeric:%d:%d:%d\n",r,errno,!!ferror(f));
 clearerr(f);errno=67;r=fwprintf(f,L"%.0d",0);
 fprintf(stderr,"read-only-zero-integer:%d:%d:%d\n",r,errno,!!ferror(f));fclose(f);
 static const wchar_t *sf[]={L"%.2f",L"%.3g",L"%.2e",L"%.2a",L"%f",L"%a",L"%.15e"};
 static const uint64_t bv[]={0,0x8000000000000000ull,0x3ff2000000000000ull,0x3ff0000000000000ull,
  0x3ff1000000000000ull,0x3fb999999999999aull,0x4024000000000000ull,1,0x7ff0000000000000ull,
  0x7ff8000000000001ull,0x7ff0000000000001ull,0x7fefffffffffffffull,
  0x3ff0000001000000ull,0x3ff0000000800000ull,0xfffffffffffffull};
 const int dirs[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 for(size_t m=0;m<sizeof dirs/sizeof *dirs;m++){
  ck(!fesetround(dirs[m]),56);
  for(size_t i=0;i<sizeof sf/sizeof *sf;i++)for(size_t j=0;j<sizeof bv/sizeof *bv;j++){
   double z;memcpy(&z,&bv[j],8);f=tmp();fpclear();
   if(m==3)ck(!feraiseexcept(FE_DIVBYZERO),57);
   errno=0;r=fwprintf(f,sf[i],z);unsigned sw=fpstatus();
   fprintf(stderr,"fpstat:%zu:%zu:%zu:%d:%x:%d\n",m,i,j,r,sw,fegetround());fclose(f);
  }
 }
 ck(!fesetround(FE_TONEAREST),58);
 return 0;
}

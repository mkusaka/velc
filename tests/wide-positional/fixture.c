#define _GNU_SOURCE
#include <stdio.h>
#include <wchar.h>
#include <stdarg.h>
#include <locale.h>
#include <unistd.h>
#include <errno.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int b,int n){if(!b){fprintf(stderr,"failure %d errno %d\n",n,errno);exit(n);}}
static int vs(wchar_t*d,size_t n,const wchar_t*f,...){va_list v;va_start(v,f);int r=vswprintf(d,n,f,v);va_end(v);return r;}
static int vf(FILE*s,const wchar_t*f,...){va_list v;va_start(v,f);int r=vfwprintf(s,f,v);va_end(v);return r;}
static int vw(const wchar_t*f,...){va_list v;va_start(v,f);int r=vwprintf(f,v);va_end(v);return r;}
static void show(wchar_t*b,size_t cap,int r,int e){
 fprintf(stderr,"%d:%d",r,e);
 for(size_t i=0;i<=cap;i++)fprintf(stderr,":%08x",(unsigned)b[i]);
 fprintf(stderr,"\n");
}
static void bytes(int fd){
 unsigned char b[256];ssize_t n=read(fd,b,sizeof b);ck(n>=0,21);
 for(ssize_t j=0;j<n;j++){fprintf(stderr,"%02x",b[j]);}fprintf(stderr,":%zd\n",n);
}
static void stream(FILE*f,int r,int e){
 int er=!!ferror(f);long p=ftell(f);
 ck(!fflush(f)&&lseek(fileno(f),0,SEEK_SET)==0,22);
 fprintf(stderr,"FILE:%d:%d:%d:%d:%ld:",r,e,er,fwide(f,0),p);
 bytes(fileno(f));fclose(f);
}
static void init(wchar_t*b){for(size_t i=0;i<128;i++)b[i]=0x12345;}
int main(int argc,char **argv){
 ck(argc>=2,30);
 int p=!strcmp(argv[1],"pos");
#ifdef OWNER
 ck(argc==3&&owned((void*)swprintf,argv[2])&&owned((void*)vswprintf,argv[2])&&
    owned((void*)fwprintf,argv[2])&&owned((void*)vfwprintf,argv[2])&&owned((void*)wprintf,argv[2])&&owned((void*)vwprintf,argv[2]),31);
#else
 (void)argv;
#endif
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),32);
 wchar_t b[128];int r=0,n=-1;long k=-1;
 long double x=0x1.0000000000000002p+63L;
 for(size_t cap=0;cap<75;cap+=5){
  init(b);errno=67;r=p?swprintf(b,cap,L"%2$d:%1$d:%2$d",17,42):swprintf(b,cap,L"%d:%d:%d",42,17,42);show(b,cap,r,errno);
  init(b);errno=67;r=p?vs(b,cap,L"%2$*1$d:%2$.*3$d",-7,45,4):vs(b,cap,L"%*d:%.*d",-7,45,4,45);show(b,cap,r,errno);
  init(b);errno=67;r=p?vs(b,cap,L"%3$*2$.*1$Lf|%3$.3La",0,-25,x):vs(b,cap,L"%*.*Lf|%.3La",-25,0,x,x);show(b,cap,r,errno);
  init(b);errno=67;r=p?swprintf(b,cap,L"%9$.*1$Lg|%8$*2$ls|%7$.*3$f|%6$hhd|%5$lc|%4$llu",
       23,-8,3,0xfffffffffffffff0ULL,(wint_t)0x20ac,257,1.125,L"é",x)
    :swprintf(b,cap,L"%.*Lg|%*ls|%.*f|%hhd|%lc|%llu",23,x,-8,L"é",3,1.125,257,(wint_t)0x20ac,0xfffffffffffffff0ULL);
  show(b,cap,r,errno);
  init(b);errno=EINVAL;r=p?swprintf(b,cap,L"%2$d:%%:%m:%1$d",5,6):swprintf(b,cap,L"%d:%%:%m:%d",6,5);show(b,cap,r,errno);
  init(b);errno=67;r=p?swprintf(b,cap,L"[%*1$m]%2$d",19,5):swprintf(b,cap,L"[%*m]%d",19,5);show(b,cap,r,errno);
  n=-1;k=-1;init(b);errno=67;r=p?vs(b,cap,L"Ω%3$ls%1$n|%2$ln%1$n",&n,&k,L"é"):vs(b,cap,L"Ω%ls%n|%ln%n",L"é",&n,&k,&n);
  show(b,cap,r,errno);fprintf(stderr,"counts:%d:%ld\n",n,k);
 }
 init(b);errno=67;r=swprintf(b,16,L"$%d$",7);show(b,16,r,errno);
 init(b);errno=67;
 r=p?swprintf(b,16,L"[%2$p]%1$d",7,(void*)&n):swprintf(b,16,L"[%p]%d",(void*)&n,7);
 show(b,16,r,errno);

 FILE*f=tmpfile();ck(!!f,33);
 errno=67;r=p?vf(f,L"[%3$*1$.*2$Lf][%5$ls]%4$n!",23,0,x,&n,L"Ω"):vf(f,L"[%*.*Lf][%ls]%n!",23,0,x,L"Ω",&n);
 int e=errno;fprintf(stderr,"FILE-count:%d\n",n);stream(f,r,e);
 f=tmpfile();ck(!!f,34);errno=67;
 r=p?fwprintf(f,L"%8$Lf %9$.1f %7$d %6$d %5$d %4$d %3$d %2$d %1$d",1,2,3,4,5,6,7,x,1.5)
    :fwprintf(f,L"%Lf %.1f %d %d %d %d %d %d %d",x,1.5,7,6,5,4,3,2,1);
 e=errno;stream(f,r,e);
 int q[2];ck(!pipe(q)&&dup2(q[1],1)==1,35);close(q[1]);
 errno=67;r=p?wprintf(L"%2$.0Lf:%1$lc",(wint_t)0x20ac,x):wprintf(L"%.0Lf:%lc",x,(wint_t)0x20ac);
 fprintf(stderr,"stdout1:%d:%d:",r,errno);
 errno=67;r=p?vw(L"%2$d%1$d",1,2):vw(L"%d%d",2,1);
 fprintf(stderr,"stdout2:%d:%d:",r,errno);ck(!fflush(stdout)&&!close(1),36);bytes(q[0]);close(q[0]);
 // Pointers share an argument whatever they point to.
 init(b);errno=67;r=swprintf(b,127,L"%1$ls:%1$s",L"Q");ck(r==3,42);show(b,127,r,errno);
 if(p){
  n=-1;errno=0;ck(swprintf(b,128,L"%1$n:%3$d",&n,2,3)==-1&&errno==EINVAL&&n==-1&&b[0]==0,41);
  errno=0;ck(swprintf(b,128,L"%0$d",1)==-1&&errno==EINVAL&&b[0]==0,43);
  errno=0;ck(swprintf(b,128,L"%1$d:%d",1,2)==-1&&errno==EINVAL&&b[0]==0,44);
  errno=0;ck(swprintf(b,128,L"%d:%2$d",1,2)==-1&&errno==EINVAL&&b[0]==0,45);
  errno=0;ck(swprintf(b,128,L"%10$d",1,2,3,4,5,6,7,8,9,10)==-1&&errno==EINVAL&&b[0]==0,46);
  // Positional width/argument aliases cannot reinterpret a GP slot as an XMM double.
  errno=0;ck(swprintf(b,128,L"%1$*1$f",23,1.0)==-1&&errno==EINVAL&&b[0]==0,47);
 }
 return 0;
}

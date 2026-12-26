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
#include <float.h>
#include <fenv.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
_Static_assert(sizeof(long double)==16 && LDBL_MANT_DIG==64 && LDBL_MAX_EXP==16384,"real x86_64 extended ABI");
static void ck(int x,int n){if(!x){fprintf(stderr,"failure %d errno %d\n",n,errno);exit(n);}}
static int vs(wchar_t *dst,size_t n,const wchar_t*f,...){va_list a;va_start(a,f);int r=vswprintf(dst,n,f,a);va_end(a);return r;}
static int vf(FILE*f,const wchar_t*g,...){va_list a;va_start(a,g);int r=vfwprintf(f,g,a);va_end(a);return r;}
static int vw(const wchar_t*g,...){va_list a;va_start(a,g);int r=vwprintf(g,a);va_end(a);return r;}
static void clear(void){
 unsigned csr;
 __asm__ volatile("fnclex; stmxcsr %0":"=m"(csr));
 csr&=~63u;__asm__ volatile("ldmxcsr %0"::"m"(csr));
}
static unsigned status(void){
 unsigned short x;unsigned csr;
 __asm__ volatile("fnstsw %0; stmxcsr %1":"=a"(x),"=m"(csr));
 return (x&63u)|((csr&63u)<<8);
}
static void filebytes(FILE*f){
 ck(fflush(f)==0,29);int fd=fileno(f);long p=ftell(f);ck(p>=0&&lseek(fd,0,SEEK_SET)==0,30);
 unsigned char b[256];long rest=p;
 while(rest>0){
  ssize_t n=read(fd,b,sizeof b);ck(n>0&&n<=rest,31);
  for(ssize_t j=0;j<n;j++){fprintf(stderr,"%02x",b[j]);}rest-=n;
 }
 fprintf(stderr,":%ld\n",p);ck(!fclose(f),32);
}
static void pair(FILE *f, int r){
 int e=errno;unsigned x=status();
 fprintf(stderr,"stream:%d:%d:%x:",r,e,x);filebytes(f);
}
static void buffer(const wchar_t *w,size_t n,int r,int e,unsigned x){
 fprintf(stderr,"buffer:%zu:%d:%d:%x",n,r,e,x);
 for(size_t j=0;j<n+1;j++){fprintf(stderr,":%08x",(unsigned)w[j]);}fprintf(stderr,"\n");
}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((void*)fwprintf,argv[1])&&owned((void*)vfwprintf,argv[1])&&owned((void*)wprintf,argv[1])&&owned((void*)vwprintf,argv[1])&&owned((void*)swprintf,argv[1])&&owned((void*)vswprintf,argv[1]),35);
#else
 (void)argc;(void)argv;
#endif
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),36);
 const long double exact=0x1.0000000000000002p+63L;
 wchar_t text[96];int c=-1;
 ck(swprintf(text,96,L"%.0Lf",exact)==19&&!wcscmp(text,L"9223372036854775809"),37);
 FILE*f=tmpfile();ck(!!f,38);
 errno=67;clear();int n=vf(f,L"Ω[%.0Lf]%n!",exact,&c);
 ck(n==23&&c==22,39);pair(f,n);
 const wchar_t *forms[]={L"%La",L"%#.0La",L"%+30.8LA",L"%-25.17La",L"%Lf",L"%.0Lf",L"%.20Le",L"% .23LG",L"%#.0Lg",L"%-50.19Lg"};
 const long double vals[]={
    0.0L,-0.0L,exact,-exact,0x1.126ae67a8e445acp+1025L,0x1.002p-16445L,-0x1.ffffp-16383L,
    LDBL_MIN,LDBL_MAX,-LDBL_MAX,0x1.12p+4096L,0x1.0000000000000002p+0L,
    __builtin_infl(),-__builtin_infl(),__builtin_nanl("0x123"),-__builtin_nanl("0x123"),__builtin_nansl("0x11")
 };
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 for(size_t m=0;m<sizeof modes/sizeof *modes;m++)for(size_t i=0;i<sizeof vals/sizeof *vals;i++)
  for(size_t j=0;j<sizeof forms/sizeof *forms;j++){
   ck(!fesetround(modes[m]),40);
   for(int z=0;z<4;z++){
    size_t cap=(size_t[]){0,1,24,95}[z];
    for(size_t k=0;k<96;k++){text[k]=(wchar_t)0x123456;}
    clear();if(m==3)ck(!feraiseexcept(FE_DIVBYZERO),41);errno=67;
    n=z%2?vs(text,cap,forms[j],vals[i]):swprintf(text,cap,forms[j],vals[i]);
    int e=errno;unsigned x=status();ck(fegetround()==modes[m]&&text[cap]==(wchar_t)0x123456,42);
    buffer(text,cap,n,e,x);
   }
   if((i+j+m)%4==0){
    f=tmpfile();ck(!!f,43);clear();if(m==3)ck(!feraiseexcept(FE_DIVBYZERO),44);
    errno=67;n=j%2?vf(f,forms[j],vals[i]):fwprintf(f,forms[j],vals[i]);
    pair(f,n);
   }
  }
 ck(!fesetround(FE_TONEAREST),45);
 f=tmpfile();ck(!!f,46);
 errno=67;clear();
 n=vf(f,L"%d %d %d %d %d %d %d %.0Lf %.0f %.0f %.0f %.0f %.0f %.0f %.0f %.0f %.0f %.0Lf",
      1,2,3,4,5,6,7,exact,1.,2.,3.,4.,5.,6.,7.,8.,9.,-exact);
 pair(f,n);
 f=tmpfile();ck(!!f,47);
 errno=67;clear();n=fwprintf(f,L"%8192.0Lf!",LDBL_MAX);ck(n==8193,48);pair(f,n);
 f=tmpfile();ck(!!f,49);
 errno=0;clear();n=fwprintf(f,L"X%.2147483648Lf",exact);ck(n==-1&&errno==EOVERFLOW,50);pair(f,n);
 int p[2];ck(!pipe(p)&&dup2(p[1],1)==1,51);close(p[1]);
 errno=67;clear();n=wprintf(L"[%.0Lf]",exact);ck(n==21,52);
 n=vw(L"%.16La",LDBL_MIN);ck(n>0,53);ck(!fflush(stdout)&&!close(1),54);
 char packet[128];ssize_t k=read(p[0],packet,sizeof packet);ck(k>21,55);
 fprintf(stderr,"stdout:");
 for(ssize_t j=0;j<k;j++){fprintf(stderr,"%02x",(unsigned char)packet[j]);}fprintf(stderr,":%zd\n",k);close(p[0]);
 for(size_t k=0;k<96;k++){text[k]=(wchar_t)0x123456;}
 clear();errno=67;n=swprintf(text,95,L"%.5000La",exact);int e=errno;unsigned x=status();
 ck(n==-1&&text[95]==(wchar_t)0x123456,56);buffer(text,95,n,e,x);
 return 0;
}

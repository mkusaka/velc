#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <fenv.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file) {
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int b,int n){if(!b){fprintf(stderr,"assert %d errno %d\n",n,errno);exit(n);}}
#ifndef OWNER
static int fault,allocs,frees;
static void *last;
void *__real_malloc(size_t);
void *__real_realloc(void *,size_t);
void __real_free(void *);
void *__wrap_malloc(size_t n){if(fault==1){errno=ENOMEM;return NULL;}void*p=__real_malloc(n);if(fault==2&&p){last=p;++allocs;}return p;}
void *__wrap_realloc(void *p,size_t n){if(fault==2&&p==last){errno=ENOMEM;return NULL;}return __real_realloc(p,n);}
void __wrap_free(void *p){if(p&&p==last){++frees;last=NULL;}__real_free(p);}
#endif
static void row(const char *s,unsigned w,unsigned wide){
 FILE*f=fmemopen((void*)s,strlen(s),"r");ck(!!f,20);
 char fmt[24];ck(snprintf(fmt,sizeof fmt,"%%%s%s%%n",w==0?"":w==3?"3":w==5?"5":"8",wide?"lf":"f")>0,21);
 double d=-77.0;float x=-77.0f;int n=-1;
 ck(feclearexcept(FE_ALL_EXCEPT)==0,22);errno=0;
 int got=wide?fscanf(f,fmt,&d,&n):fscanf(f,fmt,&x,&n);int e=errno,flags=fetestexcept(FE_ALL_EXCEPT),eof=!!feof(f);
 uint64_t u=0;
 if(wide)memcpy(&u,&d,sizeof d);else{uint32_t a=0;memcpy(&a,&x,sizeof x);u=a;}
 long pos=ftell(f);int next=fgetc(f);
 printf("%u,%u:%d,%d,%ld,%d,%d,%d,%d,%016llx\n",w,wide,got,n,pos,next,e,eof,flags,(unsigned long long)u);
 ck(fclose(f)==0,23);
}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((void*)fscanf,argv[1])&&owned((void*)fmemopen,argv[1]),30);
#else
 (void)argv;
#endif
 const char *cases[]={
  "", "x", ".", ".e+", "-x", "   .12!", "0x1p 12", "0x1p- x", "0x.1p4    012", "0x", "0x.x",
  "-0", "-0x0", "1.", ".5", "1e+", "1e-2,", "-.125", "0x1.000001p0!", "0x1.00000000000008p0!",
  "1.000000059604644775390625z","3.1415926535897932384626", "+INF!", "-infinity!", "infi!", "ix",
  "NaN", "nan(payload_42)!", "-NaN!", "nan(foo!", "nan()!", "NAN(A", "nanc",
  "0x1p-149?", "0x1p-1074?", "0x1p-150?", "0x1p-1075?", "-1e-3000!", "1e10000!"
 };
 const unsigned widths[]={0,3,5,8};
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 for(size_t m=0;m<sizeof modes/sizeof *modes;m++){
  ck(!fesetround(modes[m]),31);
  for(size_t i=0;i<sizeof cases/sizeof *cases;i++)for(size_t j=0;j<sizeof widths/sizeof *widths;j++)
   for(unsigned b=0;b<2;b++)row(cases[i],widths[j],b);
 }
 ck(!fesetround(FE_TONEAREST),32);
 char big[494];memset(big,'0',sizeof big);big[0]='1';big[1]='.';big[489]='1';big[490]='e';big[491]='0';big[492]='!';big[493]=0;
 row(big,0,1);
 int p[2];ck(!pipe(p),33);ck(write(p[1],"1.25",4)==4,34);
 FILE*f=fdopen(p[0],"r");ck(!!f,35);
 double d=0;int n=-1;ck(fscanf(f,"%4lf%n",&d,&n)==1&&d==1.25&&n==4&&!feof(f),36);
 ck(!fclose(f),37);close(p[1]);
 ck(!pipe(p),38);ck(write(p[1],"0x1p!",5)==5,39);
 f=fdopen(p[0],"r");ck(!!f,40);d=1;ck(fscanf(f,"%lf",&d)==0&&d==1&&fgetc(f)=='!',41);
 ck(!fclose(f),42);close(p[1]);
#ifndef OWNER
 if(argc>1){
  for(int k=1;k<3;k++){
   f=fmemopen(big,sizeof big-1,"r");ck(!!f,43);fault=k;d=9.0;errno=0;
   ck(fscanf(f,"%lf",&d)==EOF&&d==9.0&&errno==ENOMEM,44);fault=0;
   ck(ftell(f)==(k==1?128:256)&&fgetc(f)=='0',45);fclose(f);
  }
  ck(allocs==1&&frees==1&&!last,46);
  static char huge[65538];memset(huge,'7',sizeof huge);
  f=fmemopen(huge,sizeof huge,"r");ck(!!f,47);d=12;errno=0;
  ck(fscanf(f,"%lf",&d)==EOF&&d==12&&errno==EOVERFLOW,48);
  ck(ftell(f)==65536&&fgetc(f)=='7',49);fclose(f);
  f=fmemopen(big,sizeof big-1,"r");ck(!!f,50);
  long double other=11.0L;errno=0;
  ck(fscanf(f,"%Lf",&other)==1&&other==1.0L&&errno==0&&ftell(f)==492&&fgetc(f)=='!',51);
  fclose(f);
  f=fmemopen(big,sizeof big-1,"r");ck(!!f,52);fault=1;other=11.0L;errno=0;
  ck(fscanf(f,"%Lf",&other)==EOF&&other==11.0L&&errno==ENOMEM,53);fault=0;
  ck(ftell(f)==128&&fgetc(f)=='0',54);fclose(f);
 }
#endif
 return 0;
}

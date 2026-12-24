#define _POSIX_C_SOURCE 200809L
#include <math.h>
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
static int no_memory;
void *__real_malloc(size_t);
void *__real_realloc(void *,size_t);
void *__wrap_malloc(size_t n){ck(!no_memory,24);return __real_malloc(n);}
void *__wrap_realloc(void *p,size_t n){ck(!no_memory,25);return __real_realloc(p,n);}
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
 (void)argc;(void)argv;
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
 /* Items of any length are read without allocating. */
 static char huge[70000];memset(huge,'7',sizeof huge);
 f=fmemopen(huge,sizeof huge,"r");FILE*g=fmemopen(big,493,"r");ck(f&&g,43);
 no_memory=1;d=12;errno=0;
 ck(fscanf(f,"%lf",&d)==1&&isinf(d)&&errno==ERANGE&&feof(f),44);
 long double other=11.0L;errno=0;
 ck(fscanf(g,"%Lf",&other)==1&&other==1.0L&&errno==0&&ftell(g)==492&&fgetc(g)=='!',45);
 no_memory=0;fclose(f);fclose(g);
#endif
 return 0;
}

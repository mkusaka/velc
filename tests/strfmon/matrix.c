#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <monetary.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static uint64_t state=0xe7cc498036aab1c9ul;
static double value(void) {state^=state<<13;state^=state>>7;state^=state<<17;double x;memcpy(&x,&state,8);return x;}
int main(void){
 const char *fmt[]={"","only bytes","abcd %%","%n","%=*^+!10#7.4i","%=(12#4.0n|%-.3i",
 "%n, literal %i tail","%-15.0n","%.14i","%8n","%#0.0i","%.2n%n%n%n%n%n%n%n%n%n%n%n","%.4097n","%5000.8192i"};
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 char *m=mmap(0,5*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m+page,3*page,PROT_READ|PROT_WRITE))return 1;
 char *end=m+4*page;
 for(int loc=0;loc<2;loc++){
   if(!setlocale(LC_ALL,loc?"C.UTF-8":"C"))return 2;
   locale_t l=newlocale(LC_ALL_MASK,loc?"C":"C.UTF-8",0);if(!l)return 3;
   for(int q=0;q<4;q++){
     if(fesetround(modes[q]))return 4;
     for(unsigned f=0;f<sizeof fmt/sizeof *fmt;f++)for(unsigned i=0;i<256;i++){
       size_t n=i%81;
       if(i%9==0)n=1024;
       if(f>=12&&i%97==0)n=10000;
       char *p=end-n;p[-1]=17;memset(p,'.',n);
       double x=value();
       if(i<8){const double edge[]={0,-0.0,-1,1,0.005,-0.005,__builtin_inf(),__builtin_nan("")};x=edge[i];}
       if(feclearexcept(FE_ALL_EXCEPT))return 5;
       errno=91;
       ssize_t r=(i&1)?strfmon_l(p,n,l,fmt[f],x,-1.25,-3.25,3.25,4.25,5.25,6.25,7.25,8.25,9.25,10.25,11.25):
                      strfmon(p,n,fmt[f],x,-1.25,-3.25,3.25,4.25,5.25,6.25,7.25,8.25,9.25,10.25,11.25);
       int e=errno,a=fetestexcept(FE_ALL_EXCEPT);
       if(p[-1]!=17)return 6;
       if(fwrite(&r,sizeof r,1,stdout)!=1||fwrite(&e,sizeof e,1,stdout)!=1||fwrite(&a,sizeof a,1,stdout)!=1||fwrite(p,1,n,stdout)!=n)return 7;
     }
   }
   freelocale(l);
 }
 return munmap(m,5*page)!=0;
}

#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <errno.h>
#include <fenv.h>
#include <stdarg.h>
#include <sys/mman.h>
#include <unistd.h>
static int fmt(char *b,size_t n,const char *f,...) {
 va_list v; va_start(v,f); int x=vsnprintf(b,n,f,v); va_end(v);return x;
}
static unsigned long mix=0x1234567809991111;
static unsigned long rnd(void){mix^=mix<<13;mix^=mix>>7;mix^=mix<<17;return mix;}
int main(void) {
 char *pages=mmap(0,12288,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(pages==(void *)-1 || mprotect(pages+8192,4096,PROT_NONE))return 91;
 const char *f[]={"%Lf","%LE","%#.0Lg","%+025.3LE","%-30.15Lg","% .16Le",
    "%.23Lf","%.0Lg","%.1Lg","%.8Le","%.15Lg","%#LG","%*.*Lg %d %.1f %Lf",
    "%d %d %d %d %d %d %d %Lf %.1f %Lf","%f%f%f%f%f%f%f%f%f %Lf %.1f %Lf"};
 for(int i=0;i<192;i++){
   uint64_t s=rnd(); uint16_t e=(uint16_t)rnd(); long double x;
   if(i<10) {s=(uint64_t[]){0,0,1,2,0x4000000000000000UL,0x8000000000000000UL,0x8000000000000000UL,0xc000000000000000UL,0x8000000000000001UL,~0UL}[i];
    e=(uint16_t[]){0,0x8000,0,0,0,1,0x7fff,0xffff,0x7fff,0x7ffe}[i];}
   else if(i%11==0){e&=0x8000;s&=0x7fffffffffffffffUL;}
   else {s|=0x8000000000000000UL; if(!(e&0x7fff))e|=1;}
   memcpy(&x,&s,8); memcpy((char *)&x+8,&e,2);
   for(int m=0;m<4;m++)for(int k=0;k<15;k++)for(int h=0;h<4;h++) {
    size_t n=(size_t[]){0,1,17,128}[h]; char *b=pages+8192-n;
    if(n)memset(b,0xa5,n);
    b[-1]=0x5a;
    fesetround((int[]){FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO}[m]);
    feclearexcept(FE_ALL_EXCEPT); errno=37; int a;
    if(k==12)a=fmt(b,n,f[k],-22,9,x,23,1.0,x);
    else if(k==13)a=snprintf(b,n,f[k],1,2,3,4,5,6,7,x,1.0,x);
    else if(k==14)a=snprintf(b,n,f[k],1.,1.,1.,1.,1.,1.,1.,1.,1.,x,1.,x);
    else a=(h&1?fmt:snprintf)(b,n,f[k],x);
    int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
    printf("%d %d %d %d %d %d %d %d ",i,m,k,h,a,err,flags,b[-1]);
    for(size_t j=0;j<n;j++)printf("%02x",(unsigned char)b[j]);
    puts("");
  }}
}

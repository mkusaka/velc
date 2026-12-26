#include <stdint.h>
#include <errno.h>
#include <stdio.h>
#include <stdarg.h>
#include <string.h>
#include "../observe.h"
static int v(char *b,size_t n,const char *f,...){va_list a;va_start(a,f);int r=vsnprintf(b,n,f,a);va_end(a);return r;}
static double bits(uint64_t x){double d;memcpy(&d,&x,8);return d;}
static void emit(int r,const char *b,size_t cap){printf("%d:",r);fwrite(b,1,cap,stdout);puts("");}
static void mode(unsigned n){
 unsigned short cw;unsigned mx;
 __asm__ volatile("fnstcw %0; stmxcsr %1":"=m"(cw),"=m"(mx));
 cw=(cw&~0xc00u)|(n<<10);mx=(mx&~0x6000u)|(n<<13);
 __asm__ volatile("fldcw %0; ldmxcsr %1"::"m"(cw),"m"(mx));
}
int main(int argc,char **argv){
 (void)argv;
 if(argc>1){
    /* Long results are measured, not refused, up to INT_MAX. */
    SEE(snprintf(NULL,0,"%.4096f",1.0));SEE(snprintf(NULL,0,"%.4097f",1.0));
    SEE(snprintf(NULL,0,"%.100000e",0.1));
    SEE(snprintf(NULL,0,"%.2147483645f",1.0));SEE(snprintf(NULL,0,"%.2147483646f",1.0));SEE(snprintf(NULL,0,"%.2147483647f",1.0));
    return 0;
 }

 uint64_t special[]={0,1,2,0xfffffffffffffULL,0x10000000000000ULL,0x7fefffffffffffffULL,0x7ff0000000000000ULL,0x7ff8000000000000ULL,0x3fe0000000000000ULL,0x3ff8000000000000ULL,0x4023000000000000ULL,0x3fb999999999999aULL};
 const char *forms[]={"%f","%e","%g","% .0f","%+#22.0E","%020.5G","%-23.14g","%.17g","%.65e","%.330f","%.1090f","%.1090g","%#.0g","%.1e","%.2f","%.*lf","%+010F","%a","%A","%#.0a","%+024.1A","%.0a","%.12a","%.13a","%.14a","%la","%-18.5a"};
 char b[1450];uint64_t x=0x48395725317aa8beULL;
 for(unsigned m=0;m<4;m++){
  mode(m);
  for(unsigned i=0;i<220;i++){
   x^=x<<13;x^=x>>7;x^=x<<17;
   double d=bits(i<24?(special[i/2]|((uint64_t)(i%2)<<63)):x);
   for(unsigned j=0;j<sizeof forms/sizeof *forms;j++){
    size_t cap=(i+j)%5==0 ? 17: sizeof b;
    memset(b,0x7c,sizeof b);
    int r=j==15?v(b,cap,forms[j],7,d):v(b,cap,forms[j],d);
    emit(r,b,cap);
   }
  }
 }
 mode(0);
 const char *nine="%g:%d:%g:%d:%g:%g:%g:%g:%g:%g:%g:%g:%u";
 emit(snprintf(b,sizeof b,nine,1.5,19,2.5,31,3.5,4.5,5.5,6.5,7.5,8.5,9.5,10.5,80U),b,58);
 return 0;
}

#include <float.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include <pthread.h>
#include <fenv.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>
_Static_assert(sizeof(long double)==16 && LDBL_MANT_DIG==64 && LDBL_MAX_EXP==16384,"true SysV binary80");
static char result[20000];
static wchar_t wide[20000];
static FILE *wide_stream;
static const char expected[]="1.250 2.5 5";
static long double raw80(uint64_t sig, uint16_t e) {
 long double v;
 memcpy(&v,&sig,8); memcpy((char *)&v+8,&e,2);
 return v;
}
static void *work(void *unused) {
 (void)unused;
 const long double values[]={raw80(1,0),raw80(UINT64_MAX,0x7ffe),raw80(UINT64_MAX,0xfffe),1.25L,9.999L,0.125L,-0.5L,0.25L};
 const char *f[]={"%.12000Lg","%.12000Lf","%#.11000Le","%.10000Le","%#018.3Lg","%.0Lf","%.1Lg","%.0LE","%.0Lg","%.0Lf","%+.0LE"};
 for(int a=0;a<7;a++)for(int k=0;k<11;k++)for(int m=0;m<4;m++) {
  if(fesetround((int[]){FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO}[m]))return (void *)1;
  feclearexcept(FE_ALL_EXCEPT);
  errno=37; int r=snprintf(result,sizeof result,f[k],values[a]);
  int er=errno, flags=fetestexcept(FE_ALL_EXCEPT);
  if(r<1 || r>=(int)sizeof result)return (void *)1;
  if(printf("%d %d %d %d %d %d %s\n",a,k,m,r,er,flags,result)<0)return (void *)1;
 }
 // Keep all three ABI lanes live on this exact caller-supplied stack;
 // otherwise a future optimizer can merge mutually exclusive workspaces
 // unnoticed even though the basic 308 decimal records still pass elsewhere.
 if(fesetround(FE_TONEAREST))return (void *)2;
 if(snprintf(result,sizeof result,"%3$.3Lf %2$.1f %1$d",5,2.5,1.25L)!=11||
    strcmp(result,expected))return (void *)2;
 if(swprintf(wide,sizeof wide/sizeof *wide,L"%3$.3Lf %2$.1f %1$d",5,2.5,1.25L)!=11||
    wcscmp(wide,L"1.250 2.5 5"))return (void *)3;
 if(fwprintf(wide_stream,L"%3$.3Lf %2$.1f %1$d",5,2.5,1.25L)!=11)return (void *)4;
 if(snprintf(result,sizeof result,"%2$.12000Lf %1$d",5,values[0])!=12004)return (void *)5;
 if(swprintf(wide,sizeof wide/sizeof *wide,L"%2$.12000Lf %1$d",5,values[0])!=12004)return (void *)5;
 for(size_t i=0;i<=12004;i++)if(wide[i]!=(unsigned char)result[i])return (void *)6;
 return 0;
}
int main(void) {
 char *base=mmap(0,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(base==MAP_FAILED||mprotect(base+4096,16384,PROT_READ|PROT_WRITE))return 1;
 int p[2];
 if(pipe(p)||(wide_stream=fdopen(p[1],"w"))==0)return 4;
 pthread_attr_t attr; pthread_t t; void *result_value;
 if(pthread_attr_init(&attr)||pthread_attr_setstack(&attr,base+4096,16384))return 2;
 if(pthread_create(&t,&attr,work,0)||pthread_join(t,&result_value)||result_value)return 3;
 if(fclose(wide_stream))return 5;
 char b[sizeof expected];
 if(read(p[0],b,sizeof b)!=(ssize_t)(sizeof b-1)||close(p[0]))return 6;
 b[sizeof b-1]=0;
 return strcmp(b,expected)!=0;
}

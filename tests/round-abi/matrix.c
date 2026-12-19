#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <malloc.h>
/* Force all addresses to be observed even with ordinary compiler optimizations. */
typedef void(*Any)(void);
static Any volatile addresses[]={(Any)lrint,(Any)llrint,(Any)lround,(Any)llround,
(Any)lrintf,(Any)llrintf,(Any)lroundf,(Any)llroundf,(Any)strchr,(Any)index,(Any)memalign,(Any)aligned_alloc};
static uint64_t h=UINT64_C(1469598103934665603);
static unsigned count;
static void observe(uint64_t z){h=(h^z)*UINT64_C(1099511628211);}
int main(void){
 for(unsigned i=0;i<sizeof addresses/sizeof*addresses;i++)for(unsigned j=0;j<i;j++)if(addresses[i]==addresses[j])return 3;
 char source[5]={'a',(char)0xe9,'a','!',0};
 for(int t=-256;t<512;t++){
   char *a=index(source,t),*b=strchr(source,t);
   if(a!=b)return 4;
   int wanted=-1;for(int i=0;i<5;i++)if((unsigned char)source[i]==(unsigned char)t){wanted=i;break;}
   if((a?a-source:-1)!=wanted)return 5;
 }
 for(size_t a=1;a<=4096;a*=2){
    unsigned char *p=memalign(a,3*a), *q=aligned_alloc(a,3*a);
    if(!p||!q||p==q||(uintptr_t)p%a||(uintptr_t)q%a)return 6;
    p[3*a-1]=91;q[3*a-1]=17;if(p[3*a-1]!=91||q[3*a-1]!=17)return 7;free(p);free(q);
 }
 const unsigned qset[]={0,1,2,3,7,18,127,129,1024,838859,1048574};
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 for(int m=0;m<4;m++)for(unsigned j=0;j<sizeof qset/sizeof*qset;j++)
 for(unsigned r=0;r<8;r++)for(unsigned neg=0;neg<2;neg++)for(unsigned api=0;api<8;api++){
  unsigned q=qset[j];double x=(double)(8*q+r)/8.0;if(neg)x=-x;float xf=(float)x;
  unsigned up=(api%4>=2)?(r>=4):m==0?(r>4||(r==4&&(q&1))):m==1?(neg&&r):m==2?(!neg&&r):0;
  long long expect=neg?-(long long)(q+up):(long long)(q+up);
  if(fesetround(modes[m]) || feclearexcept(FE_ALL_EXCEPT))return 8;
  errno=73;
  long long y=api==0?lrint(x):api==1?llrint(x):api==2?lround(x):api==3?llround(x):
              api==4?lrintf(xf):api==5?llrintf(xf):api==6?lroundf(xf):llroundf(xf);
  if(y!=expect||errno!=73)return 9;
  observe((uint64_t)y);observe((unsigned)fetestexcept(FE_ALL_EXCEPT));count++;
 }
 printf("rows=%u digest=%016llx\n",count,(unsigned long long)h);return count!=5632;
}

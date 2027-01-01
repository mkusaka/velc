#define _GNU_SOURCE
#include <wchar.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include <limits.h>
#include <unistd.h>
#include <sys/mman.h>
static uint64_t h=UINT64_C(1469598103934665603);
static unsigned count;
static void record(unsigned x){h=(h^x)*UINT64_C(1099511628211);count++;}
static int test(void){
 wchar_t overlap[]={1,1,(wchar_t)-1,1};
 int expected=overlap[1]<overlap[2]?-1:1;
 if(wmemcmp(overlap,overlap+1,3)!=expected||wmemcmp(overlap+1,overlap,3)!=-expected||wmemcmp(overlap,overlap,4))return 114;
 wchar_t a[150],b[150],c[150];static const wchar_t vals[]={0,1,-1,INT_MIN,INT_MAX,0x01010101,0x12345678,-12345678,0x7f7f7f7f,(int)0x80808080u};
 for(int n=0;n<=68;n++)for(unsigned v=0;v<sizeof vals/sizeof vals[0];v++)for(int off=0;off<8;off++){
   for(int j=0;j<150;j++)a[j]=b[j]=c[j]=vals[(j+3)%10];
   if(wmemset(a+off,vals[v],n)!=a+off)return 101;
   for(int j=0;j<n;j++){c[j+off]=vals[v];}
   if(memcmp(a,c,sizeof a))return 102;
   if(wmemcpy(b+off,a+off,n)!=b+off||memcmp(a,b,sizeof a))return 103;
   for(unsigned k=0;k<10;k++){
      wchar_t *found=wmemchr(a+off,vals[k],n);
      int idx=-1;for(int j=0;j<n;j++)if(a[off+j]==vals[k]){idx=j;break;}
      if((found?found-(a+off):-1)!=idx){return 104;}
      record((unsigned)idx);
   }
   if(wmemcmp(a,b,150)!=0)return 105;
   for(int j=0;j<n;j++){
      wchar_t old=b[j+off];b[j+off]=vals[(v+3)%10];
      int expected=a[j+off]<b[j+off]?-1:a[j+off]>b[j+off]?1:0;
      int got=wmemcmp(a+off,b+off,n);if(got!=expected)return 106;record((unsigned)got);b[j+off]=old;
   }
 }
 for(int n=0;n<=68;n++)for(int from=0;from<=16;from++)for(int to=0;to<=16;to++){
   for(int i=0;i<150;i++){a[i]=b[i]=vals[(i+1)%10];}
   memmove(b+to,b+from,(size_t)n*4);
   if(wmemmove(a+to,a+from,n)!=a+to||memcmp(a,b,sizeof a)){return 107;}
   record((unsigned)a[to]);
 }
 long pg=sysconf(_SC_PAGESIZE);if(pg<=0)return 108;
 unsigned char *x=mmap(NULL,3*(size_t)pg,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(x==MAP_FAILED||mprotect(x+pg,(size_t)pg,PROT_READ|PROT_WRITE))return 109;
 for(int len=0;len<=30;len++){
    wchar_t *p=(wchar_t *)(x+pg*2)-len;
    if(wmemset(p,0x12345678,len)!=p||wmemchr(p,23,len)!=NULL)return 110;
    if(wmemcpy(b,p,len)!=b||wmemcmp(b,p,len))return 111;
    if(wmemmove(p,b,len)!=p){return 112;}
    record((unsigned)len);
 }
 if(munmap(x,3*(size_t)pg))return 113;
 return 0;
}
int main(void){int r=test();if(r)return r;printf("wmem %u checks %016llx\n",count,(unsigned long long)h);return 0;}

#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>
enum {slots=512};
static unsigned char *p[slots];
static size_t lens[slots];
static uint64_t ns(void){struct timespec t;if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t))exit(6);return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;}
static unsigned long rss(void){FILE *f=fopen("/proc/self/statm","r");unsigned long a=0,b=0;if(f){if(fscanf(f,"%lu %lu",&a,&b)!=2)b=0;fclose(f);}return b;}
int main(int argc,char **argv){
 if(argc!=2)return 1;
 size_t sz=strtoul(argv[1],0,10); unsigned result=0;
 uint64_t start=ns();
 for(unsigned round=0;round<24;round++){
   for(unsigned i=0;i<slots;i++){
     unsigned j=(i*173+round)&(slots-1);
     size_t n=sz+(j&31);
     if(p[j]){ if(p[j][0]!=(unsigned char)j||p[j][lens[j]-1]!=(unsigned char)(j+13))return 2; result+=p[j][0];free(p[j]);}
     p[j]=malloc(n);if(!p[j])return 3;lens[j]=n;
     p[j][0]=(unsigned char)j;p[j][n-1]=(unsigned char)(j+13);
   }
 }
 uint64_t end=ns();
 unsigned long live=rss();
 for(unsigned j=0;j<slots;j++)free(p[j]);
 printf("%llu %u %lu %lu\n",(unsigned long long)(end-start),result,live,rss());
 return 0;
}

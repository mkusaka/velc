#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/stat.h>

typedef int (*Compare)(const void*,const void*);
typedef void (*Sort)(void*,size_t,size_t,Compare);
static volatile unsigned long sink;
static uint32_t rng=0x81109db1;
static uint32_t rnd(void){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng;}
static int compare(const void *a,const void *b){
    uint32_t x,y; __builtin_memcpy(&x,a,4);__builtin_memcpy(&y,b,4);return (x>y)-(x<y);
}
static unsigned long ns(void) {
    struct timespec t;
    if(clock_gettime(CLOCK_MONOTONIC_RAW,&t)!=0)abort();
    return (unsigned long)t.tv_sec*1000000000UL+(unsigned long)t.tv_nsec;
}
int main(int argc,char **argv){
    Sort f=qsort;
    if(argc>2) return 2;
    if(argc==2){
        void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
        if(!h)abort();
        f=(Sort)dlsym(h,"qsort");
        Dl_info info;
        struct stat expected, actual;
        if (!f || !dladdr((void *)f,&info) || !info.dli_fname ||
            stat(argv[1], &expected) || stat(info.dli_fname, &actual) ||
            actual.st_dev!=expected.st_dev || actual.st_ino!=expected.st_ino) {
            fputs("candidate qsort not owned by the requested ELF\n",stderr);
            return 3;
        }
    }
    const size_t N[]={12,128,1024,8192};
    const size_t W[]={4,16,64};
    for(size_t i=0;i<sizeof N/sizeof *N;i++)for(size_t j=0;j<sizeof W/sizeof *W;j++)for(int m=0;m<5;m++){
        size_t n=N[i],w=W[j],bytes=n*w,reps=49152/n;
        unsigned char *ref=malloc(bytes),*buf=malloc(bytes*reps);
        if(!ref||!buf)abort();
        rng=0x9919b756;
        for(size_t k=0;k<n;k++){
           uint32_t key=m==1?(uint32_t)k:m==2?(uint32_t)(n-k):m==3?1:m==4?rnd()%19:rnd();
           __builtin_memcpy(ref+k*w,&key,4);
           memset(ref+k*w+4,(int)(k%251),w-4);
        }
        for(size_t k=0;k<reps;k++)memcpy(buf+k*bytes,ref,bytes);
        f(buf,n,w,compare); memcpy(buf,ref,bytes);
        unsigned long begin=ns();
        for(size_t k=0;k<reps;k++)f(buf+k*bytes,n,w,compare);
        unsigned long end=ns();
        for(size_t k=0;k<reps;k++){
            const unsigned char *ptr=buf+k*bytes;
            for(size_t q=1;q<n;q++) if(compare(ptr+(q-1)*w,ptr+q*w)>0)abort();
            sink+=ptr[0];
        }
        printf("%zu,%zu,%d,%.3f\n",n,w,m,(double)(end-begin)/(double)reps);
        free(ref);free(buf);
    }
}

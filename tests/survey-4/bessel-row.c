#define _XOPEN_SOURCE 700
#include <assert.h>
#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static volatile double sink;
static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
#define RUN(name,call,n) do { \
    double r=(call); assert(isfinite(r)); printf("%s",name); \
    if(timed) { uint64_t start=ticks(); for(unsigned j=0;j<(n);j++)sink=(call); \
        printf(" %" PRIu64 " %u",ticks()-start,(unsigned)(n)); } \
    putchar('\n'); \
} while(0)
int main(int argc,char **argv)
{
    static const double inputs[]={0.6,2.001,3.9,7.999,18.13,1.0e9,1.0e70,1.0e180};
    static const char *const one_names[]={"j0","j1","y0","y1"};
    static double (*const one[])(double)={j0,j1,y0,y1};
    static double (*const many[])(int,double)={jn,yn};
    static const int orders[]={0,1,12,3,80};
    static const double more[]={18.13,18.13,27.0,1.0e70,250.0};
    int timed=argc==2&&!strcmp(argv[1],"time");
    char name[64];
    for(unsigned f=0;f<4;f++)for(unsigned i=0;i<sizeof inputs/sizeof *inputs;i++) {
        snprintf(name,sizeof name,"bessel/%s/%u",one_names[f],i);
        RUN(name,one[f](inputs[i]),8192);
    }
    for(unsigned f=0;f<2;f++)for(unsigned i=0;i<sizeof orders/sizeof *orders;i++) {
        snprintf(name,sizeof name,"bessel/%s/%u",f?"yn":"jn",i);
        RUN(name,many[f](orders[i],more[i]),4096);
    }
}

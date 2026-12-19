#define _GNU_SOURCE
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
typedef union{double f;uint64_t u;} U;
typedef union{float f;uint32_t u;} V;
static unsigned long long ticks(void){
    struct timespec t;
    if(clock_gettime(CLOCK_MONOTONIC_RAW,&t))exit(3);
    return 1000000000ull*(unsigned long long)t.tv_sec+(unsigned long long)t.tv_nsec;
}
int main(int argc,char **argv){
    if(argc!=2)return 2;
    unsigned which=(unsigned)atoi(argv[1]),wide=which%2,edge=which/2; U d[256],s[256]; V f[256],sf[256];
    unsigned long long hash=0, state=0x15983076aa43ebc1ull;
    for(unsigned i=0;i<256;i++){
        uint64_t u=(state^=state<<13,state^=state>>7,state^=state<<17,state);
        uint32_t v=(uint32_t)(u>>32);
        double delta=(double)(u&0x7fffff)*0x1p-24;
        float deltaf=(float)(v&0x1fff)*0x1p-14f;
        d[i].f=(edge ? -1065.0 : (double)((int)(u%2001)-1000)*0.125)+delta;
        f[i].f=(edge ? -145.0f : (float)((int)(v%201)-100)*0.125f)+deltaf;
    }
    for(unsigned rep=0;rep<100;rep++)for(unsigned i=0;i<256;i++) {
        if(wide)s[i].f=exp2(d[i].f);else sf[i].f=exp2f(f[i].f);
    }
    unsigned long long start=ticks();
    for(unsigned rep=0;rep<3000;rep++)for(unsigned i=0;i<256;i++){
        if(wide)s[i].f=exp2(d[i].f);else sf[i].f=exp2f(f[i].f);
    }
    unsigned long long end=ticks();
    for(unsigned i=0;i<256;i++)hash=hash*1315423911ull+(wide?s[i].u:sf[i].u);
    printf("%.3f %016llx\n",(double)(end-start)/(3000*256),hash);
    return 0;
}

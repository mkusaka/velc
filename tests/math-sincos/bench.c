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
    unsigned which=(unsigned)atoi(argv[1]),wide=which%2,large=which/2; U d[256],s[256],c[256];V f[256],sf[256],cf[256];
    unsigned long long hash=0, state=0x15983076aa43ebc1ull;
    for(unsigned i=0;i<256;i++){
        uint64_t u=(state^=state<<13,state^=state>>7,state^=state<<17,state);
        uint32_t v=(uint32_t)(u>>32);
        unsigned de=large?(1080+((u>>52)%963)):(1021+((u>>52)%8)), fe=large?(164+((v>>23)%88)):(125+((v>>23)%8));
        d[i].u=(u&0x800fffffffffffffull)|((uint64_t)de<<52); f[i].u=(v&0x807fffffu)|(fe<<23);
    }
    unsigned long long start=ticks();
    for(unsigned rep=0;rep<1000;rep++)for(unsigned i=0;i<256;i++){
        if(wide){
#ifdef SEPARATE
            s[i].f=sin(d[i].f); c[i].f=cos(d[i].f);
#else
            sincos(d[i].f,&s[i].f,&c[i].f);
#endif
        }else{
#ifdef SEPARATE
            sf[i].f=sinf(f[i].f); cf[i].f=cosf(f[i].f);
#else
            sincosf(f[i].f,&sf[i].f,&cf[i].f);
#endif
        }
    }
    unsigned long long end=ticks();
    for(unsigned i=0;i<256;i++)hash=hash*1315423911ull+(wide?(s[i].u+3*c[i].u):(sf[i].u+3*cf[i].u));
    printf("%.3f %016llx\n",(double)(end-start)/(1000*256),hash);
    return 0;
}

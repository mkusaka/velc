#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}

static void one(size_t align,size_t size)
{
    void *p=NULL;
    assert(!posix_memalign(&p,align,size));
    assert(p && (uintptr_t)p%align==0);
    *(volatile unsigned char *)p=11;
    free(p);
}

int main(int argc,char **argv)
{
    if(argc==2&&!strcmp(argv[1],"trace")) {
        for(unsigned i=0;i<16;i++) one(64,512);
        return 0;
    }
    const size_t aligns[]={16,64,128,256,4096};
    const size_t sizes[]={32,512,2048,4096};
    for(unsigned a=0;a<5;a++) for(unsigned b=0;b<4;b++) {
        size_t align=aligns[a],size=sizes[b];
        one(align,size);
        printf("alignment/%zu/%zu",align,size);
        if(argc==2) {
            const unsigned reps=8192;
            const uint64_t start=stamp();
            for(unsigned i=0;i<reps;i++) one(align,size);
            printf(" %" PRIu64 " %u",stamp()-start,reps);
        }
        putchar('\n');
    }
}

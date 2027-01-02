#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
static int order(const void *a,const void *b)
{
    int x=*(const int *)a,y=*(const int *)b;
    return (x>y)-(x<y);
}
int main(int argc,char **argv)
{
    const unsigned reps=8192;
    const char *name="velc_survey_no_such_symbol";
    assert(!dlsym(RTLD_DEFAULT,name));
    printf("dlsym/static/miss");
    if(argc==2&&!strcmp(argv[1],"time")) {
        uint64_t start=ticks();
        for(unsigned i=0;i<reps;i++)assert(!dlsym(RTLD_DEFAULT,name));
        printf(" %" PRIu64 " %u",ticks()-start,reps);
    }
    putchar('\n');
    int seed[16], values[16];
    for(int i=0;i<16;i++) seed[i]=i*73%256;
    memcpy(values,seed,sizeof values);
    qsort(values,16,sizeof *values,order);
    assert(values[0]==0);
    printf("qsort/16/permutation");
    if(argc==2&&!strcmp(argv[1],"time")) {
        uint64_t start=ticks();
        for(unsigned i=0;i<2048;i++) {
            memcpy(values,seed,sizeof values);
            qsort(values,16,sizeof *values,order);
        }
        printf(" %" PRIu64 " 2048",ticks()-start);
    }
    putchar('\n');
}

#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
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
}

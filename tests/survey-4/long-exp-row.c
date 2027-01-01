#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}

int main(int argc,char **argv)
{
    long double ld;
    const char *input="1.2345678912348911234e-1400!";
    assert(sscanf(input,"%Le",&ld)==1&&ld>0);
    printf("sscanf/long-double-exp");
    if(argc==2&&!strcmp(argv[1],"time")) {
        const unsigned reps=8192;
        int r=0;
        uint64_t start=stamp();
        for(unsigned i=0;i<reps;i++) r=sscanf(input,"%Le",&ld);
        uint64_t elapsed=stamp()-start;
        assert(r==1&&ld>0);
        printf(" %" PRIu64 " %u",elapsed,reps);
    }
    putchar('\n');
}

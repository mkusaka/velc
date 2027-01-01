#define _XOPEN_SOURCE 700
#include <assert.h>
#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
static volatile long double sink;

int main(int argc,char **argv)
{
    static const struct {const char *name; long double (*call)(long double), x;} rows[]={
        {"tanl/direct",tanl,0.375L}, {"tanl/medium",tanl,30001.0L}, {"tanl/negative",tanl,-30001.0L},
        {"tanl/refine",tanl,0xc.90fdaa22168c235p+11L}, {"tanl/large",tanl,1e100L},
        {"sinl/medium",sinl,314159.1L}, {"cosl/medium",cosl,271828.1L}
    };
    for(unsigned i=0;i<sizeof rows/sizeof *rows;i++) {
        assert(isfinite(rows[i].call(rows[i].x)));
        printf("%s",rows[i].name);
        if(argc==2&&!strcmp(argv[1],"time")) {
            const unsigned reps=8192;
            uint64_t start=stamp();
            for(unsigned j=0;j<reps;j++) sink=rows[i].call(rows[i].x);
            printf(" %" PRIu64 " %u",stamp()-start,reps);
        }
        putchar('\n');
    }
}

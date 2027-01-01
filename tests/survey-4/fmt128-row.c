#define _XOPEN_SOURCE 700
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
    static const struct { const char *name,*fmt; long double x; } rows[]={
        {"fixed","%.18Lf",0.125L}, {"fixed-inexact","%.18Lf",1.234567890123456789L},
        {"fixed-high-precision","%.110Lf",0x1.07ab89f3p-32L},
        {"exp","%.25Le",1.234567891234567891L}, {"general","%.17Lg",0x1.ffffp+27L},
        {"compact-low","%.36Le",0x1.ffffp-32L}, {"full-low","%.36Le",0x1.ffffp-33L},
        {"compact-high","%+.0Lf",-0x1.ffffp+32L}, {"full-high","%+.0Lf",-0x1.ffffp+33L},
        {"zero","%.18Lf",-0.0L}, {"binary64-control","%.18f",0.125L},
        {"large","%.18Le",0x1.01p+16000L}, {"tiny","%.18Le",0x1.01p-16000L}
    };
    char out[256];
    for(unsigned i=0;i<sizeof rows/sizeof *rows;i++) {
        int n=i==10?snprintf(out,sizeof out,rows[i].fmt,(double)rows[i].x):snprintf(out,sizeof out,rows[i].fmt,rows[i].x);
        assert(n>0&&(size_t)n==strlen(out));
        if(i==0)assert(!strcmp(out,"0.125000000000000000"));
        printf("decimal128/%s",rows[i].name);
        if(argc==2&&!strcmp(argv[1],"time")) {
            const unsigned reps=i<11?8192:48;
            uint64_t start=stamp();
            for(unsigned j=0;j<reps;j++)
                if(i==10)n=snprintf(out,sizeof out,rows[i].fmt,(double)rows[i].x);
                else n=snprintf(out,sizeof out,rows[i].fmt,rows[i].x);
            uint64_t ns=stamp()-start;
            assert(n>0);
            printf(" %" PRIu64 " %u",ns,reps);
        }
        putchar('\n');
    }
}

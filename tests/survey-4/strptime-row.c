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
    static const struct { const char *name,*text,*fmt; int left; } rows[]={
      {"ISO","2023-09-17 19:10:22","%Y-%m-%d %T",0},
      {"year","2023!","%Y",1},
      {"one-digit","1!","%m",1},
      {"two-digit","12!","%m",1},
      {"three-digit","366!","%j",1},
      {"early-invalid","x","%m",-1},
      {"out-of-range","13!","%m",-1},
      {"truncated","2023-09-17 19:10:","%Y-%m-%d %T",-1},
      {"time","8:2:60!","%T",1},
      {"time-invalid","8:99:00","%T",-1},
      {"time-separator","08.02:00","%T",-1},
      {"named","Sun Sep 17 19:10:22 2023","%c",0},
    };
    for(unsigned i=0;i<sizeof rows/sizeof *rows;i++) {
        struct tm tm;
        const unsigned reps=8192;
        memset(&tm,0,sizeof tm);
        char *r=strptime(rows[i].text,rows[i].fmt,&tm);
        assert(rows[i].left<0 ? !r : r&&strlen(r)==(size_t)rows[i].left);
        if(!i)assert(tm.tm_year==123&&tm.tm_mday==17&&tm.tm_sec==22);
        printf("strptime/%s",rows[i].name);
        if(argc==2&&!strcmp(argv[1],"time")) {
            uint64_t start=stamp();
            for(unsigned j=0;j<reps;j++) {
                memset(&tm,0,sizeof tm);
                r=strptime(rows[i].text,rows[i].fmt,&tm);
            }
            uint64_t elapsed=stamp()-start;
            assert(!!r==(rows[i].left>=0));
            printf(" %" PRIu64 " %u",elapsed,reps);
        }
        putchar('\n');
    }
}

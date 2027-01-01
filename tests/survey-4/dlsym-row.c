#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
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
    const char *const symbol[]={"printf","velc_survey_no_such_symbol"};
    const char *const name[]={"dlsym/owned/hit","dlsym-dlerror/owned/miss"};
    for(unsigned i=0;i<2;i++) {
        void *p=dlsym(RTLD_DEFAULT,symbol[i]);
        if(i) assert(!p&&dlerror());
        else assert(p==(void *)printf);
        printf("%s",name[i]);
        if(argc==2&&!strcmp(argv[1],"time")) {
            const unsigned reps=8192;
            uint64_t start=stamp();
            for(unsigned j=0;j<reps;j++) {
                p=dlsym(RTLD_DEFAULT,symbol[i]);
                if(i) (void)dlerror();
            }
            uint64_t ns=stamp()-start;
            assert(i ? !p : p==(void *)printf);
            printf(" %" PRIu64 " %u",ns,reps);
        }
        putchar('\n');
    }
}

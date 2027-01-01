#define _XOPEN_SOURCE 700
#include <assert.h>
#include <inttypes.h>
#include <locale.h>
#include <regex.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#ifdef COUNT_ALLOC
static size_t asks[64], count;
static int recording;
extern void *__real_malloc(size_t), *__real_realloc(void *,size_t);
static void ask(size_t n) { if(recording) { assert(count<64); asks[count++]=n; } }
void *__wrap_malloc(size_t n) {ask(n);return __real_malloc(n);}
void *__wrap_realloc(void *p,size_t n) {ask(n);return __real_realloc(p,n);}
#endif

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}

int main(int argc,char **argv)
{
    const char *patterns[]={"^literal[0-9]+$","^([[:alpha:]]+)-([0-9]+)-(red|blue)$","a.*(blue|green)$","^(a|aa)+z$","^(a|aa)+z$","^(a|aa)+z$","^abcdefghijklmnop(q|r)+s$","^a(.*)b$","a.*(blue|green)$","\\(a*\\)b\\1"};
    const char *inputs[]={"literal1729","word-1729-blue","a123b456c789blue","aaaaaaaaaaaaaaaaaaaaaaaaab","aaaaaaaaaaaaaaaaaaaaaaaaaz","aaaaaaaaaaaaaaaaaaaaaaaaab","abcdefghijklmnoprrrqs","aaééb","a123b456c789blue","xaabaa"};
    regex_t re;
    for(unsigned i=0;i<sizeof inputs/sizeof *inputs;i++) {
        assert(setlocale(LC_ALL,i==7 ? "C.UTF-8" : "C"));
        assert(!regcomp(&re,patterns[i],(i==9?0:REG_EXTENDED)|(i==5?REG_NOSUB:0)));
        regmatch_t m[4];
        unsigned n=i==8?0:4;
#ifdef COUNT_ALLOC
        count=0;recording=1;
#endif
        int rc=regexec(&re,inputs[i],n,m,0), want=i==3||i==5?REG_NOMATCH:0;
        if(rc!=want)fprintf(stderr,"regexec/%u: got %d, want %d\n",i,rc,want);
        assert(rc==want);
        printf("regexec/%u",i);
#ifdef COUNT_ALLOC
        recording=0;
        for(size_t j=0;j<count;j++) printf(" %zu",asks[j]);
#endif
        if(argc==2&&!strcmp(argv[1],"time")) {
            const unsigned reps=1024;
            uint64_t start=stamp();
            for(unsigned j=0;j<reps;j++) rc=regexec(&re,inputs[i],n,m,0);
            uint64_t elapsed=stamp()-start;
            assert(rc==want);
            printf(" %" PRIu64 " %u",elapsed,reps);
        }
        putchar('\n');
        regfree(&re);
    }
}

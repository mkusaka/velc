#define _GNU_SOURCE
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t now(void) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t)==0);
    return UINT64_C(1000000000)*t.tv_sec+t.tv_nsec;
}
#define RUN(label, count, expression, valid) do { \
    int n=timed ? (count) : 1; \
    uint64_t start=timed ? now() : 0; \
    for(int i=0;i<n;++i) { __asm__ volatile("":::"memory"); expression; } \
    uint64_t elapsed=timed ? now()-start : 0; \
    assert(valid); \
    if(timed) printf("%s %llu %d\n",label,(unsigned long long)elapsed,n); \
} while(0)

int main(int argc, char **argv) {
    (void)argv;
    int timed=argc>1,rc,used;
    char dst[128],buffer[8192];
    const char *volatile s="hello";
    const char *volatile none=NULL;
    FILE *f=fopen("/dev/null","w");
    assert(f&&setvbuf(f,buffer,_IOFBF,sizeof buffer)==0);
    RUN("buffer/string",131072,rc=snprintf(dst,sizeof dst,"%s",s),rc==5&&!strcmp(dst,"hello"));
    RUN("buffer/limit",131072,rc=snprintf(dst,sizeof dst,"%8.3s",s),rc==8&&!strcmp(dst,"     hel"));
    RUN("buffer/positional",65536,rc=snprintf(dst,sizeof dst,"%2$s:%1$d",42,s),rc==8&&!strcmp(dst,"hello:42"));
    RUN("buffer/null",65536,rc=snprintf(dst,sizeof dst,"%s",none),rc==6&&!strcmp(dst,"(null)"));
    RUN("buffer/wide",32768,rc=snprintf(dst,sizeof dst,"%ls",L"hello"),rc==5&&!strcmp(dst,"hello"));
    RUN("buffer/integer",131072,rc=snprintf(dst,sizeof dst,"%+010d",12345),rc==10&&!strcmp(dst,"+000012345"));
    RUN("buffer/float",32768,rc=snprintf(dst,sizeof dst,"%.3f",1.25),rc==5&&!strcmp(dst,"1.250"));
    RUN("buffer/count",32768,rc=snprintf(dst,sizeof dst,"%s%n",s,&used),rc==5&&used==5);
    RUN("buffer/escaped",65536,rc=snprintf(dst,sizeof dst,"a%%%%b:%s%%",s),rc==11&&!strcmp(dst,"a%%b:hello%"));
    RUN("file/string",65536,rc=fprintf(f,"%s\n",s),rc==6);
    RUN("file/positional",65536,rc=fprintf(f,"%2$s:%1$d\n",42,s),rc==9);
    assert(fclose(f)==0);
    return 0;
}

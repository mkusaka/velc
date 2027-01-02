#define _GNU_SOURCE
#include <assert.h>
#include <locale.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>
#include <wctype.h>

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
    int timed=argc>1,rc;
    wint_t value;
    regex_t r;
    regmatch_t m[3];
    assert(setlocale(LC_ALL,"C.UTF-8"));
    wctype_t alpha=wctype("alpha");
    assert(alpha);
    volatile wint_t ascii='Q', greek=0x3a9, supplementary=0x10400, invalid=0x110000;
    RUN("class/ascii",262144,value=iswctype(ascii,alpha),value==1);
    RUN("class/greek",262144,value=iswctype(greek,alpha),value==1);
    RUN("lower/greek",262144,value=towlower(greek),value==0x3c9);
    RUN("lower/plane1",262144,value=towlower(supplementary),value==0x10428);
    RUN("upper/invalid",262144,value=towupper(invalid),value==0x110000);
    assert(!regcomp(&r,"^(ab+)(c)$",REG_EXTENDED));
    RUN("regex/plain",8192,rc=regexec(&r,"abbbc",3,m,0),rc==0&&m[1].rm_eo==4&&m[2].rm_so==4);
    regfree(&r);
    assert(!regcomp(&r,"^(a|aa)+z$",REG_EXTENDED));
    RUN("regex/alternation",4096,rc=regexec(&r,"aaaaaaaaaaaaaaaaaaaaaaaay",3,m,0),rc==REG_NOMATCH);
    regfree(&r);
    assert(!regcomp(&r,"^\\(ab\\)\\1$",0));
    RUN("regex/backref",8192,rc=regexec(&r,"abab",3,m,0),rc==0&&m[1].rm_eo==2);
    regfree(&r);
    assert(!regcomp(&r,"^[[:alpha:]]+$",REG_EXTENDED));
    RUN("regex/class",8192,rc=regexec(&r,"\xce\xa9\xce\xb1",3,m,0),rc==0&&m[0].rm_eo==4);
    regfree(&r);
    assert(!regcomp(&r,"^[\xce\xa9]+$",REG_ICASE|REG_EXTENDED));
    RUN("regex/icase",8192,rc=regexec(&r,"\xcf\x89\xce\xa9",3,m,0),rc==0&&m[0].rm_eo==4);
    regfree(&r);
    RUN("regex/compile",2048,{rc=regcomp(&r,"^([[:alpha:]]+|[0-9]+)$",REG_EXTENDED);if(rc==0)regfree(&r);},rc==0);
    return 0;
}

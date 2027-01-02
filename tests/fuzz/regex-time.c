#include <assert.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>

static double cpu(void)
{
    struct timespec t;
    assert(clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t)==0);
    return t.tv_sec + t.tv_nsec * 1e-9;
}
int main(int argc, char **argv)
{
    static const struct { int flags; const char *pattern,*subject; } cases[] = {
        {0,"\\(\\(\\2\\)\\(.*\\)\\(.*\\)\\)*","aaa"},
        {6,"\\(\\(\\2\\)\\(.*\\)\\(.*\\)\\)*","9aa"},
        {6,"\\(\\(\\2\\|\\)*\\(.*\\)\\(.*\\)a\\)*","\\9aa"},
        {0,"\\(\\(\\2\\).*\\(\\)\\|\\w\\(\\2\\)a\\)***","aaaaa"},
        {0,"\\(\\(\\2\\|\\)a*\\)*","aaa"},
        {0,"\\(\\(\\2\\|\\|.\\)a*\\)*",")a]aaaa%"},
    };
    assert(argc == 3);
    unsigned c=(unsigned)atoi(argv[1]),n=(unsigned)atoi(argv[2]);
    assert(c<sizeof cases/sizeof *cases && n<=strlen(cases[c].subject));
    char subject[16];
    memcpy(subject,cases[c].subject,n); subject[n]=0;
    const struct rlimit cap={1ul<<30,1ul<<30};
    assert(setrlimit(RLIMIT_AS,&cap)==0);
    regex_t r; regmatch_t m[3];
    int status=regcomp(&r,cases[c].pattern,cases[c].flags);
    if(status) {printf("compile %d\n",status); return 0;}
    double start=cpu();
    status=regexec(&r,subject,3,m,0);
    printf("exec %d%s %.6f s\n",status,status==REG_ESPACE?" (memory cap)":"",cpu()-start);
    regfree(&r);
}

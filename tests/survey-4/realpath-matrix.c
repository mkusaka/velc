#define _XOPEN_SOURCE 700
#include <assert.h>
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}

static char expected[4096], output[4096];
static int timed;

static void case_of(const char *name,const char *input,int error,int allocate)
{
    char *r=realpath(input,allocate ? NULL : output);
    if(error) assert(!r&&errno==error);
    else {assert(r&&!strcmp(r,expected)); if(allocate)free(r);}
    printf("%s",name);
    if(timed) {
        const unsigned reps=2048;
        uint64_t start=stamp();
        for(unsigned j=0;j<reps;j++) {
            r=realpath(input,allocate ? NULL : output);
            if(allocate)free(r);
        }
        printf(" %" PRIu64 " %u",stamp()-start,reps);
    }
    putchar('\n');
}

int main(int argc,char **argv)
{
    char cwd[4096], nested[192];
    assert(getcwd(cwd,sizeof cwd));
    assert(snprintf(expected,sizeof expected,"%s/input",cwd)>0);
    if(argc==2&&!strcmp(argv[1],"trace")) {
        for(unsigned i=0;i<16;i++) assert(realpath("files/../input",output));
        return 0;
    }
    timed=argc==2&&!strcmp(argv[1],"time");
    assert(!symlink("files","alias")||errno==EEXIST);
    assert(!symlink("../input","files/link")||errno==EEXIST);
    assert(!symlink(expected,"abs-link")||errno==EEXIST);
    case_of("realpath/dir-up-input","files/../input",0,0);
    case_of("realpath/input","input",0,0);
    case_of("realpath/absolute",expected,0,0);
    case_of("realpath/directory-symlink","alias/../input",0,0);
    case_of("realpath/relative-symlink","files/link",0,0);
    case_of("realpath/absolute-symlink","abs-link",0,0);
    case_of("realpath/allocating","files/../input",0,1);
    case_of("realpath/ENOTDIR","input/",ENOTDIR,0);
    case_of("realpath/ENOENT","files/missing",ENOENT,0);
    memset(nested,'n',sizeof nested-1); nested[sizeof nested-1]=0;
    assert(!mkdir(nested,0700)||errno==EEXIST);
    assert(!chdir(nested));
    case_of("realpath/long-cwd-up","../input",0,0);
    case_of("realpath/long-cwd-abs",expected,0,0);
    assert(getcwd(expected,sizeof expected));
    case_of("realpath/long-cwd-dot",".",0,0);
}

#define _GNU_SOURCE 1
#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <ulimit.h>
#include <unistd.h>

#define CHILD(p) do { if(!(p))_Exit(__LINE__); } while(0)
#define MAIN(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);return 94;} } while(0)
static void child(void)
{
    // If already below this bound, do not raise even our own hard limit.
    struct rlimit initial;
    CHILD(getrlimit(RLIMIT_FSIZE,&initial)==0);
    if(initial.rlim_max<8192||initial.rlim_cur<1537)_Exit(77);
    struct rlimit fixed={1537,8192};
    if(setrlimit(RLIMIT_FSIZE,&fixed)!=0)_Exit(77);
    // Never write files, including stdout/stderr, under the reduced cap.
    errno=0;
    CHILD(ulimit(UL_GETFSIZE)==3&&errno==0);
    CHILD(ulimit(INT_MIN)==3&&errno==0);
    CHILD(ulimit(UL_SETFSIZE,3L)==3&&errno==0);
    struct rlimit actual;
    CHILD(getrlimit(RLIMIT_FSIZE,&actual)==0&&actual.rlim_cur==1536&&actual.rlim_max==8192);
    CHILD(ulimit(UL_SETFSIZE,LONG_MIN)==0&&errno==0);
    CHILD(getrlimit(RLIMIT_FSIZE,&actual)==0&&actual.rlim_cur==0&&actual.rlim_max==8192);
    errno=0;
    CHILD(ulimit(UL_SETFSIZE,LONG_MAX)==-1&&errno==EINVAL);
    CHILD(getrlimit(RLIMIT_FSIZE,&actual)==0&&actual.rlim_cur==0&&actual.rlim_max==8192);
    _Exit(0);
}
int main(void)
{
    struct rlimit before,after;
    MAIN(getrlimit(RLIMIT_FSIZE,&before)==0);
    errno=71;
    MAIN(ulimit(UL_GETFSIZE)==(long)(before.rlim_cur/512)&&errno==71);
    MAIN(ulimit(1025)==(long)(before.rlim_cur/512)&&errno==71);
    pid_t p=fork();
    MAIN(p>=0);if(!p)child();
    int s;MAIN(waitpid(p,&s,0)==p&&WIFEXITED(s));
    MAIN(getrlimit(RLIMIT_FSIZE,&after)==0&&before.rlim_cur==after.rlim_cur&&before.rlim_max==after.rlim_max);
    if(WEXITSTATUS(s)==77){puts("own child set unavailable; parent/get-only behavior verified");return 77;}
    if(WEXITSTATUS(s)){fprintf(stderr,"child assertion line %d\n",WEXITSTATUS(s));return 95;}
    puts("real private child: 512-byte floor and modulo setters, hard bound, parent unchanged");
    return 0;
}

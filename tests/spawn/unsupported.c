#define _GNU_SOURCE
#include <spawn.h>
#include <errno.h>
#include <unistd.h>
int main(int argc,char **argv) {
    if (argc>1) _exit(90);
    posix_spawnattr_t attr;
    pid_t untouched=54321;
    char *args[]={argv[0],"forked",0};
    char *env[]={0};
    if (posix_spawnattr_init(&attr)!=0) return 101;
    if (posix_spawnattr_setflags(&attr,POSIX_SPAWN_SETSCHEDPARAM)!=0) return 102;
    if (posix_spawn(&untouched,argv[0],0,&attr,args,env)!=ENOTSUP || untouched!=54321) return 103;
    if (posix_spawnattr_setflags(&attr,POSIX_SPAWN_SETSCHEDULER)!=0) return 104;
    if (posix_spawn(&untouched,argv[0],0,&attr,args,env)!=ENOTSUP || untouched!=54321) return 105;
    return 48;
}

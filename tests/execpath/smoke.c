#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

_Static_assert(sizeof(struct rlimit)==16 && _Alignof(struct rlimit)==8, "limits ABI");
_Static_assert(sizeof(struct rusage)==272 && offsetof(struct rusage,ru_maxrss)==32, "usage ABI");
#define CHECK(c,n) do { if (!(c)) return (n); } while (0)
static int run(char *const av[],char *const env[]) {
    int s;
    pid_t p=fork();
    if (p<0) return -2;
    if (!p) {
        if (env) execvpe(av[0],av,env);
        else execvp(av[0],av);
        _exit(errno);
    }
    if (waitpid(p,&s,0)!=p || !WIFEXITED(s)) return -3;
    return WEXITSTATUS(s);
}
int main(int argc,char **argv) {
    if (argc==2) return getenv("VELC_CASE") && !strcmp(getenv("VELC_CASE"),argv[1]) ? 67 : 68;

    // All mutations are in the test process or its private working directory.
    struct rlimit lim, old;
    CHECK(getrlimit(RLIMIT_NOFILE,&lim)==0 && lim.rlim_cur<=lim.rlim_max, 101);
    CHECK(prlimit(getpid(),RLIMIT_NOFILE,0,&old)==0 && old.rlim_cur==lim.rlim_cur && old.rlim_max==lim.rlim_max,102);
    errno=0;
    CHECK(getrlimit(-1,&old)==-1 && errno==EINVAL,103);
    struct rusage u;
    memset(&u,0x5a,sizeof(u));
    CHECK(getrusage(RUSAGE_SELF,&u)==0 && u.ru_utime.tv_usec>=0 && u.ru_utime.tv_usec<1000000,104);
    for(size_t i=144;i<sizeof(u);++i) CHECK(((unsigned char *)&u)[i]==0x5a,105);
    CHECK(getrusage(0x123456,&u)==-1 && errno==EINVAL,106);
    int status;
    pid_t p=fork();
    CHECK(p>=0,107);
    if(!p) {
        struct rlimit cur=lim, check;
        if (cur.rlim_cur>64) cur.rlim_cur=64;
        int r=setrlimit(RLIMIT_NOFILE,&cur);
        r|=getrlimit(RLIMIT_NOFILE,&check);
        _exit((r==0 && check.rlim_cur==cur.rlim_cur && check.rlim_max==cur.rlim_max)?70:71);
    }
    CHECK(waitpid(p,&status,0)==p && WIFEXITED(status) && WEXITSTATUS(status)==70,108);
    CHECK(getrlimit(RLIMIT_NOFILE,&old)==0 && old.rlim_cur==lim.rlim_cur,109);
    CHECK(mkdir("bin",0700)==0 && mkdir("deny",0700)==0,110);
    CHECK(symlink(argv[0],"bin/probe")==0 && symlink(argv[0],"probe")==0,111);
    int f=open("deny/probe",O_CREAT|O_EXCL|O_WRONLY,0600);
    CHECK(f>=0 && close(f)==0,112);
    f=open("bad",O_CREAT|O_EXCL|O_WRONLY,0700);
    CHECK(f>=0 && write(f,"not an executable\n",18)==18 && close(f)==0,113);
    char *av[]={"probe","passed",0};
    char *env[]={"VELC_CASE=passed","PATH=./nonexistent",0};
    CHECK(setenv("VELC_CASE","passed",1)==0 && setenv("PATH","./deny:./missing:./bin",1)==0,114);
    CHECK(run(av,0)==67 && run(av,env)==67,115); // always search caller's PATH
    CHECK(setenv("PATH","./deny:./missing",1)==0 && run(av,0)==EACCES,116);
    CHECK(setenv("PATH","./missing:./bad",1)==0 && run(av,0)==ENOTDIR,117);
    CHECK(setenv("PATH","./missing::./deny",1)==0 && run(av,0)==67,118);
    CHECK(setenv("PATH","",1)==0 && run(av,env)==67,119);
    av[0]="./bin/probe";
    CHECK(setenv("PATH","./missing",1)==0 && run(av,env)==67,120);
    av[0]="./bad";
    CHECK(run(av,0)==ENOEXEC,121); // no shell fallback
    av[0]="";
    CHECK(run(av,0)==ENOENT,122);
    char oversized[257];
    memset(oversized,'x',256);
    oversized[256]=0; av[0]=oversized;
    CHECK(run(av,0)==ENAMETOOLONG,123);
    char path[5000];
    memset(path,'a',4500);
    memcpy(path+4500,":./bin",7);
    av[0]="probe";
    CHECK(setenv("PATH",path,1)==0 && run(av,env)==67,124);
    memset(path,'a',4500);
    path[4500]=0;
    CHECK(setenv("PATH",path,1)==0 && run(av,env)==ENOENT,125);
    CHECK(unsetenv("PATH")==0,126);
    av[0]="./bin/probe";
    CHECK(run(av,env)==67,127);
    return 41;
}

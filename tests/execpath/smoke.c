#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/syscall.h>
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
        int r=env ? execvpe(av[0],av,env) : execvp(av[0],av);
        _exit(r==-1 ? errno : 99);
    }
    if (waitpid(p,&s,0)!=p || !WIFEXITED(s)) return -3;
    return WEXITSTATUS(s);
}
#define A4 "count","2","3","4"
#define A6 A4,"5","6"
#define A8 A6,"7","8"
#define A14 A8,"9","10","11","12","13","14"
#define A15 A14,"15"
#define A30 A15,"16","17","18","19","20","21","22","23","24","25","26","27","28","29","30"
/* The program that a list starts: each argument is its own number. */
static int counted(int argc,char **argv) {
    const char *e=getenv("VELC_CASE");
    for (int i=2;i<argc;i++) if (atoi(argv[i])!=i) return 90;
    if (argv[argc] || strcmp(argv[0],"probe")) return 91;
    return 100+argc+(e && !strcmp(e,"list") ? 50 : 0);
}
static int list(int kind) {
    char *env[]={"VELC_CASE=list",0}, *alone[]={"VELC_CASE=alone",0};
    int s,r=0;
    pid_t p=fork();
    if (p<0) return -2;
    if (!p) {
        switch (kind) {
        case 0: r=execle("./bin/probe","probe",(char *)0,alone); break;
        case 4: r=execl("./bin/probe","probe",A4,(char *)0); break;
        case 6: r=execl("./bin/probe","probe",A6,(char *)0); break;
        case 8: r=execl("./bin/probe","probe",A8,(char *)0); break;
        case 14: r=execl("./bin/probe","probe",A14,(char *)0); break;
        case 15: r=execl("./bin/probe","probe",A15,(char *)0); break;
        case 30: r=execl("./bin/probe","probe",A30,(char *)0); break;
        case 54: r=execle("./bin/probe","probe",A4,(char *)0,env); break;
        case 58: r=execle("./bin/probe","probe",A8,(char *)0,env); break;
        case 80: r=execle("./bin/probe","probe",A30,(char *)0,env); break;
        case 55: r=execle("./bin/probe","probe",A4,"5",(char *)0,env); break;
        case 65: r=execle("./bin/probe","probe",A15,(char *)0,env); break;
        case 208: r=execlp("other","probe",A8,(char *)0); break;
        case 230: r=execlp("other","probe",A30,(char *)0); break;
        }
        _exit(r==-1 ? errno : 99);
    }
    if (waitpid(p,&s,0)!=p || !WIFEXITED(s)) return -3;
    return WEXITSTATUS(s);
}
/* A long list that starts nothing keeps no memory. */
static int long_lists(void) {
    struct rlimit room={32<<20,32<<20};
    if (setrlimit(RLIMIT_AS,&room)) return 1;
    for (int i=0;i<20000;i++) {
        errno=0;
        if (execl("./missing","probe",A30,(char *)0)!=-1 || errno!=ENOENT) return 2;
    }
    return 60;
}
/* A kernel without prlimit64. */
static int old_kernel(const struct rlimit *lim) {
    struct { unsigned short code; unsigned char yes,no; unsigned k; } rules[]={
        {0x20,0,0,0},{0x15,0,1,SYS_prlimit64},{6,0,0,0x50000|ENOSYS},{6,0,0,0x7fff0000}};
    struct { unsigned short len; void *rules; } program={4,rules};
    if (syscall(SYS_prctl,38,1,0,0,0) || syscall(SYS_prctl,22,2,&program,0,0)) return 1;
    struct rlimit got={1,2}, cur=*lim;
    if (prlimit(0,RLIMIT_NOFILE,0,&got)!=-1 || errno!=ENOSYS) return 2;
    if (getrlimit(RLIMIT_NOFILE,&got) || got.rlim_cur!=lim->rlim_cur || got.rlim_max!=lim->rlim_max) return 3;
    cur.rlim_cur=32;
    if (setrlimit(RLIMIT_NOFILE,&cur) || getrlimit(RLIMIT_NOFILE,&got)) return 4;
    if (got.rlim_cur!=32 || got.rlim_max!=lim->rlim_max) return 5;
    got.rlim_cur=7;
    errno=0;
    if (getrlimit(-1,&got)!=-1 || errno!=EINVAL || got.rlim_cur!=7) return 6;
    errno=0;
    if (setrlimit(-1,&cur)!=-1 || errno!=EINVAL) return 7;
    return 60;
}
static int status_of(pid_t p) {
    int s;
    return waitpid(p,&s,0)==p && WIFEXITED(s) ? WEXITSTATUS(s) : -1;
}
int main(int argc,char **argv) {
    if (argc>1 && !strcmp(argv[1],"count")) return counted(argc,argv);
    if (argc==1 && getenv("VELC_CASE") && !strcmp(getenv("VELC_CASE"),"alone")) return 66;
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
    // The longest entry that is tried, and the first one that is not.
    memset(path,'a',4096);
    memcpy(path+4095,":./bin",7);
    CHECK(setenv("PATH",path,1)==0 && run(av,env)==ENAMETOOLONG,130);
    memset(path,'a',4096);
    memcpy(path+4096,":./bin",7);
    CHECK(setenv("PATH",path,1)==0 && run(av,env)==67,131);
    path[880]=0;
    CHECK(setenv("PATH",path,1)==0 && run(av,env)==ENAMETOOLONG,132);
    CHECK(mkdir("other",0700)==0 && symlink("../bad","other/probe")==0,133);
    CHECK(setenv("PATH","./other:./bin",1)==0 && run(av,0)==ENOEXEC,134);
    av[0]="bin/probe";
    CHECK(setenv("PATH","./missing",1)==0 && run(av,env)==67,135);
    CHECK(setenv("PATH","./missing:./bin",1)==0 && symlink(argv[0],"bin/other")==0,136);
    CHECK(list(0)==66 && list(4)==105 && list(6)==107 && list(8)==109,137);
    CHECK(list(14)==115 && list(15)==116 && list(30)==131,138);
    CHECK(list(54)==155 && list(58)==159 && list(80)==181,139);
    CHECK(list(55)==156 && list(65)==166,145);
    CHECK(list(208)==109 && list(230)==131,140);
    p=fork();
    CHECK(p>=0,141);
    if(!p) _exit(long_lists());
    CHECK(status_of(p)==60,142);
    p=fork();
    CHECK(p>=0,143);
    if(!p) _exit(old_kernel(&lim));
    CHECK(status_of(p)==60,144);
    CHECK(unsetenv("PATH")==0,126);
    char *usual[]={"true",0};
    CHECK(run(usual,0)==0,128);
    av[0]="./bin/probe";
    CHECK(run(av,env)==67,127);
    return 41;
}

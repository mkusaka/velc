#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define C(x,n) do{if(!(x))return n;}while(0)
int main(int argc,char**argv) {
    if(argc==2) return 79;
    int a=open("owned",O_CREAT|O_EXCL|O_RDWR,0600);
    int b=open("owned",O_RDWR);
    C(a>=0 && b>=0,101);
    C(flock(a,LOCK_EX|LOCK_NB)==0,102);
    C(flock(b,LOCK_EX|LOCK_NB)==-1 && errno==EWOULDBLOCK,103);
    C(flock(a,LOCK_UN)==0 && flock(b,LOCK_EX|LOCK_NB)==0,104);
    C(close(a)==0 && close(b)==0,105);
    C(flock(-1,LOCK_EX)==-1 && errno==EBADF,106);
    errno=0;
    int nice=getpriority(PRIO_PROCESS,0);
    C(nice>=-20 && nice<=19 && errno==0,107);
    C(getpriority(-1,0)==-1 && errno==EINVAL,108);
    C(setpriority(-1,0,0)==-1 && errno==EINVAL,109);
    pid_t child=fork();
    C(child>=0,110);
    if(!child) _exit(77);
    struct rusage ru;
    int status;
    C(wait3(&status,0,&ru)==child && WIFEXITED(status) && WEXITSTATUS(status)==77,111);
    C(wait3(&status,WNOHANG,&ru)==-1 && errno==ECHILD,112);
    char name[256];
    C(ttyname_r(-1,name,sizeof(name))==EBADF,113);
    a=open("owned",O_RDONLY);
    C(a>=0 && ttyname_r(a,name,sizeof(name))==ENOTTY && close(a)==0,114);
    a=open("/dev/ptmx",O_RDWR|O_NOCTTY);
    C(a>=0 && ttyname_r(a,name,1)==ERANGE,115);
    C(ttyname_r(a,name,sizeof(name))==0,116);
    struct stat x,y;
    C(stat(name,&x)==0 && fstat(a,&y)==0 && x.st_dev==y.st_dev && x.st_ino==y.st_ino,117);
    C(close(a)==0,118);
    char *args[]={argv[0],"vforked",0};
    char *env[]={0};
    pid_t vf=vfork();
    if(!vf) {execve(args[0],args,env);_exit(78);}
    C(vf>0 && waitpid(vf,&status,0)==vf && WIFEXITED(status) && WEXITSTATUS(status)==79,119);
    return 49;
}

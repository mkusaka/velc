#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <sched.h>
#include <spawn.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

_Static_assert(sizeof(posix_spawnattr_t)==336 && _Alignof(posix_spawnattr_t)==8,"spawn attr ABI");
_Static_assert(offsetof(posix_spawnattr_t,__mask)==136 && offsetof(posix_spawnattr_t,__fn)==272,"spawn attr layout");
_Static_assert(sizeof(posix_spawn_file_actions_t)==80 && _Alignof(posix_spawn_file_actions_t)==8,"spawn actions ABI");
#define C(x,n) do {if(!(x))return n;}while(0)
static int collect(pid_t p,int wanted) {
    int s;
    return waitpid(p,&s,0)==p && WIFEXITED(s) && WEXITSTATUS(s)==wanted;
}
int main(int argc,char **argv) {
    if (argc==2) {
        if (!strcmp(argv[1],"plain")) return 72;
        if (strcmp(argv[1],"redirect")) return 90;
        char b[8];
        C(read(0,b,sizeof(b))==5 && !memcmp(b,"hello",5),91);
        C(getenv("VELC_CHILD") && !strcmp(getenv("VELC_CHILD"),"123"),92);
        sigset_t sig; struct sigaction sa;
        C(sigprocmask(SIG_SETMASK,0,&sig)==0 && sigismember(&sig,SIGUSR2)==1,93);
        C(sigaction(SIGUSR1,0,&sa)==0 && sa.sa_handler==SIG_DFL,94);
        C(write(1,b,5)==5,95);
        return 71;
    }
    char cwd[4096],expected[4096],buf[4096];
    C(getcwd(cwd,sizeof(cwd))!=0,101);
    C(mkdir("sub",0700)==0,102);
    C(symlink(argv[0],"probe")==0,103);
    int dir=open("sub",O_RDONLY|O_DIRECTORY|O_CLOEXEC);
    C(dir>=0,104);
    int fd=openat(dir,"input",O_CREAT|O_WRONLY|O_EXCL,0600);
    C(fd>=0 && write(fd,"hello",5)==5 && close(fd)==0,105);
    // Force standard CLOEXEC edge case from musl adddup2(s,s).
    int sentinel=fcntl(dir,F_DUPFD_CLOEXEC,30);
    C(sentinel>=30,106);
    posix_spawn_file_actions_t act;
    memset(&act,0x73,sizeof(act));
    C(posix_spawn_file_actions_init(&act)==0,107);
    for(size_t i=0;i<sizeof(act);++i) if(i<8 || i>=16) C(((unsigned char *)&act)[i]==0x73,108);
    C(posix_spawn_file_actions_addclose(&act,-1)==EBADF &&
      posix_spawn_file_actions_adddup2(&act,-1,0)==EBADF &&
      posix_spawn_file_actions_addopen(&act,-1,"x",0,0)==EBADF &&
      posix_spawn_file_actions_addfchdir_np(&act,-1)==EBADF,109);
    C(posix_spawn_file_actions_addfchdir_np(&act,sentinel)==0,110);
    C(posix_spawn_file_actions_addclose(&act,sentinel)==0,111);
    char input[]="input";
    C(posix_spawn_file_actions_addopen(&act,0,input,O_RDONLY,0)==0,112);
    input[0]='x';  /* actions store private copies */
    C(posix_spawn_file_actions_addopen(&act,1,"output",O_CREAT|O_EXCL|O_WRONLY,0600)==0,113);
    C(posix_spawn_file_actions_adddup2(&act,1,1)==0,114);
    // The synchronization fd usually occupies this range. Every target must remain safe.
    for(int target=4;target<12;++target) C(posix_spawn_file_actions_addclose(&act,target)==0,115);

    struct sigaction ignore={.sa_handler=SIG_IGN}; C(sigemptyset(&ignore.sa_mask)==0 && sigaction(SIGUSR1,&ignore,0)==0,116);
    sigset_t d,mask,check;
    C(sigemptyset(&d)==0 && sigaddset(&d,SIGUSR1)==0 && sigemptyset(&mask)==0 && sigaddset(&mask,SIGUSR2)==0,117);
    posix_spawnattr_t a;
    C(posix_spawnattr_init(&a)==0 && posix_spawnattr_setsigdefault(&a,&d)==0 &&
      posix_spawnattr_setsigmask(&a,&mask)==0 && posix_spawnattr_setflags(&a,POSIX_SPAWN_SETSIGDEF|POSIX_SPAWN_SETSIGMASK)==0,118);
    short flags;
    C(posix_spawnattr_setflags(&a,-1)==EINVAL && posix_spawnattr_getflags(&a,&flags)==0 &&
      flags==(POSIX_SPAWN_SETSIGDEF|POSIX_SPAWN_SETSIGMASK),119);
    C(posix_spawnattr_setpgroup(&a,123)==0,120);
    pid_t gp;
    C(posix_spawnattr_getpgroup(&a,&gp)==0 && gp==123,121);
    C(posix_spawnattr_getsigmask(&a,&check)==0 && sigismember(&check,SIGUSR2)==1,122);
    C(posix_spawnattr_getsigdefault(&a,&check)==0 && sigismember(&check,SIGUSR1)==1,123);
    struct sched_param sp;
    memset(&sp,0x71,sizeof(sp));
    struct sched_param sp_copy=sp;
    int policy=123456;
    posix_spawnattr_t a_copy=a;
    C(posix_spawnattr_setschedpolicy(&a,0)==ENOSYS &&
      posix_spawnattr_getschedpolicy(&a,&policy)==ENOSYS && policy==123456 &&
      posix_spawnattr_setschedparam(&a,&sp)==ENOSYS &&
      posix_spawnattr_getschedparam(&a,&sp)==ENOSYS &&
      !memcmp(&a,&a_copy,sizeof(a)) && !memcmp(&sp,&sp_copy,sizeof(sp)),124);
    char *av[]={argv[0],"redirect",0}, *env[]={"VELC_CHILD=123","PATH=./missing",0};
    C(setenv("PATH",cwd,1)==0,125);
    pid_t p=-1;
    C(posix_spawnp(&p,"probe",&act,&a,av,env)==0 && collect(p,71),126);
    C(posix_spawn_file_actions_destroy(&act)==0 && posix_spawnattr_destroy(&a)==0,127);
    C(sigprocmask(SIG_SETMASK,0,&check)==0 && sigismember(&check,SIGUSR2)==0,128);
    C(sigaction(SIGUSR1,0,&ignore)==0 && ignore.sa_handler==SIG_IGN,129);
    fd=openat(dir,"output",O_RDONLY);
    C(fd>=0 && read(fd,buf,sizeof(buf))==5 && !memcmp(buf,"hello",5) && close(fd)==0,130);
    C(getcwd(expected,sizeof(expected))!=0 && !strcmp(expected,cwd),131);
    av[1]="plain";
    C(posix_spawn(&p,argv[0],0,0,av,env)==0 && collect(p,72),132);
    C(posix_spawn_file_actions_init(&act)==0 &&
      posix_spawn_file_actions_addchdir_np(&act,"missing") ==0,133);
    p=654321;
    C(posix_spawn(&p,argv[0],&act,0,av,env)==ENOENT && p==654321,134);
    C(posix_spawn_file_actions_destroy(&act)==0 && posix_spawn_file_actions_init(&act)==0,135);
    C(posix_spawn_file_actions_adddup2(&act,654321,0)==0,136);
    C(posix_spawn(&p,argv[0],&act,0,av,env)==EBADF && p==654321,137);
    C(posix_spawn_file_actions_destroy(&act)==0,138);
    C(posix_spawn(&p,"./not-an-executable",0,0,av,env)==ENOENT && p==654321,139);
    C(close(sentinel)==0 && close(dir)==0,140);
    return 47;
}

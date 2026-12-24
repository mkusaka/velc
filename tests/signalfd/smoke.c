#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <sys/signalfd.h>
#include <sys/wait.h>
#include <unistd.h>
#define REQ(x) do {if(!(x)){fprintf(stderr,"signalfd line %d errno %d\n",__LINE__,errno);return 1;}}while(0)

/* Fail only modern signalfd4 with ENOSYS in the disposable fixture child;
 * both unmodified libcs then run their genuine old kernel syscall. */
static int old_kernel(void) {
    typedef struct {uint16_t op;uint8_t jt,jf;uint32_t k;} insn;
    struct {unsigned short n;const insn *code;} prog;
    static const insn code[]={
       {0x20,0,0,0}, {0x15,0,1,289}, {0x06,0,0,0x00050026}, {0x06,0,0,0x7fff0000}
    };
    prog.n=sizeof code/sizeof *code;prog.code=code;
    long r;
    register long a4 __asm__("r10")=0,a5 __asm__("r8")=0,a6 __asm__("r9")=0;
    __asm__ volatile("syscall":"=a"(r):"a"(157L),"D"(38L),"S"(1L),"d"(0L),
                     "r"(a4),"r"(a5),"r"(a6):"rcx","r11","memory");
    if(r)return -1;
    __asm__ volatile("syscall":"=a"(r):"a"(317L),"D"(1L),"S"(0L),"d"(&prog):"rcx","r11","memory");
    return r!=0;
}
static int sample(int legacy) {
    sigset_t ours, listen, restore, pending;
    struct {unsigned before;struct signalfd_siginfo info;unsigned after;} data={42,{0},92};
    const int flags=SFD_NONBLOCK|SFD_CLOEXEC;
    REQ(sigemptyset(&ours)==0 && sigaddset(&ours,SIGUSR1)==0 && sigaddset(&ours,SIGUSR2)==0);
    REQ(sigprocmask(SIG_BLOCK,&ours,&restore)==0);
    if(legacy)REQ(!old_kernel());
    REQ(sigemptyset(&listen)==0 && sigaddset(&listen,SIGUSR1)==0);
    errno=77;
    int fd=signalfd(-1,&listen,flags);
    REQ(fd>=0 && errno==77 && fcntl(fd,F_GETFD)==FD_CLOEXEC &&
        (fcntl(fd,F_GETFL)&O_NONBLOCK));
    REQ(read(fd,&data.info,sizeof data.info)==-1 && errno==EAGAIN);
    REQ(kill(getpid(),SIGUSR1)==0 && sigpending(&pending)==0 && sigismember(&pending,SIGUSR1));
    REQ(read(fd,&data.info,sizeof data.info-1)==-1 && errno==EINVAL);
    REQ(read(fd,&data.info,sizeof data.info)==sizeof data.info &&
        data.info.ssi_signo==SIGUSR1 && data.info.ssi_code==SI_USER &&
        data.info.ssi_pid==(uint32_t)getpid() && data.info.ssi_uid==(uint32_t)getuid() &&
        data.before==42 && data.after==92);
    REQ(sigemptyset(&listen)==0 && sigaddset(&listen,SIGUSR2)==0 &&
        signalfd(fd,&listen,flags)==fd);
    REQ(raise(SIGUSR2)==0 && read(fd,&data.info,sizeof data.info)==sizeof data.info &&
        data.info.ssi_signo==SIGUSR2);
    REQ(read(fd,&data.info,sizeof data.info)==-1 && errno==EAGAIN);
    REQ(signalfd(-2,&listen,0)==-1 && errno==EBADF);
    int unrecognized=signalfd(-1,&listen,0x40000000);
    if(legacy){REQ(unrecognized>=0 && close(unrecognized)==0);}
    else{REQ(unrecognized==-1 && errno==EINVAL);}
    REQ(close(fd)==0 && sigprocmask(SIG_SETMASK,&restore,0)==0);
    return 0;
}
int main(int argc,char **argv) {
    (void)argv;
    int status; pid_t pid=fork();
    REQ(pid>=0);
    if(pid==0)_exit(sample(argc>1));
    REQ(waitpid(pid,&status,0)==pid && WIFEXITED(status) && WEXITSTATUS(status)==0);
    puts(argc>1?"legacy signalfd syscall and fcntl policy passed":"modern signalfd descriptor and self signals passed");
    return 101;
}

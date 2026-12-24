#define _GNU_SOURCE
#include <errno.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

#define OWN_PIDFD 198
#define S(x) BPF_STMT(BPF_LD|BPF_W|BPF_ABS, offsetof(struct seccomp_data,x))
#define J(v,t,f) BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,v,t,f)
#define R(v) BPF_STMT(BPF_RET|BPF_K,v)
#define DENY R(SECCOMP_RET_ERRNO | EPERM)
#define DENY_SYS(v) J(SYS_##v,0,1), DENY
#define ALLOW R(SECCOMP_RET_ALLOW)
#define ARG(v,i) S(args[i]), J(v,0,1), DENY
static int seal(void)
{
    struct sock_filter code[]={
        S(arch),J(AUDIT_ARCH_X86_64,1,0),R(SECCOMP_RET_KILL_PROCESS),
        S(nr),BPF_JUMP(BPF_JMP|BPF_JGE|BPF_K,0x40000000U,0,1),DENY,
        DENY_SYS(kill),DENY_SYS(tkill),DENY_SYS(tgkill),DENY_SYS(rt_sigqueueinfo),
        DENY_SYS(rt_tgsigqueueinfo),DENY_SYS(pidfd_open),DENY_SYS(pidfd_getfd),
        DENY_SYS(socket),DENY_SYS(socketpair),DENY_SYS(recvmsg),DENY_SYS(recvmmsg),
        DENY_SYS(ioctl),DENY_SYS(close_range),DENY_SYS(ptrace),
        DENY_SYS(unshare),DENY_SYS(setns),DENY_SYS(process_vm_writev),
        J(SYS_close,0,4), ARG(OWN_PIDFD,0), S(nr),
        J(SYS_dup2,0,4), ARG(OWN_PIDFD,1), S(nr),
        J(SYS_dup3,0,4), ARG(OWN_PIDFD,1), S(nr),
        J(SYS_pidfd_send_signal,0,8), S(args[0]), J(OWN_PIDFD,1,0), DENY,
            S(args[1]), J(0,1,0), J(SIGTERM,0,1), ALLOW, DENY, ALLOW
    };
    /* Each close/dup block reloads nr separately (the false branch did not load args). */
    struct sock_fprog p={(unsigned short)(sizeof code/sizeof *code),code};
    return prctl(PR_SET_NO_NEW_PRIVS,1,0,0,0) || prctl(PR_SET_SECCOMP,SECCOMP_MODE_FILTER,&p);
}

int main(int argc,char **argv)
{
    if (argc!=4 || (strcmp(argv[3],"fast") && strcmp(argv[3],"slow"))) return 100;
    if (prctl(PR_SET_CHILD_SUBREAPER,1,0,0,0)) return 101;
    pid_t leader=fork();
    if (leader<0) return 102;
    if (!leader) {
        long fd=syscall(SYS_pidfd_open,getpid(),0);
        if (fd<0 || fd==OWN_PIDFD || dup2((int)fd,OWN_PIDFD)!=OWN_PIDFD || close((int)fd)) _exit(103);
        if (seal()) _exit(104);
        if (syscall(SYS_kill,getpid(),0)!=-1 || errno!=EPERM) _exit(110);
        if (syscall(SYS_pidfd_open,getpid(),0)!=-1 || errno!=EPERM) _exit(111);
        if (syscall(SYS_dup2,0,OWN_PIDFD)!=-1 || errno!=EPERM) _exit(112);
        if (syscall(SYS_pidfd_send_signal,OWN_PIDFD,SIGCONT,0,0)!=-1 || errno!=EPERM) _exit(113);
        if (syscall(SYS_pidfd_send_signal,OWN_PIDFD,0,0,0)) _exit(114);
        char *args[]={"timeout","1",argv[2],argv[3],NULL};
        char *env[]={"PATH=","LC_ALL=C",NULL};
        execve(argv[1],args,env);
        _exit(105);
    }
    int status, ours=-1, watchers=0;
    for (;;) {
        pid_t got=waitpid(-1,&status,0);
        if (got<0 && errno==EINTR) continue;
        if (got<0 && errno==ECHILD) break;
        if (got<0) return 106;
        if (got==leader) ours=status;
        else if (WIFEXITED(status) && WEXITSTATUS(status)==0) watchers++;
        else watchers=-100;
    }
    if (ours<0 || watchers!=1) return 108;
    if (WIFEXITED(ours)) return WEXITSTATUS(ours);
    if (WIFSIGNALED(ours) && WTERMSIG(ours)==SIGTERM) return 64+SIGTERM;
    return 109;
}

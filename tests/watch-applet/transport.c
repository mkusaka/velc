#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

#define WORK_FD 198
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
        DENY_SYS(pidfd_send_signal), DENY_SYS(process_vm_writev),
        DENY_SYS(socket),DENY_SYS(socketpair),DENY_SYS(recvmsg),DENY_SYS(recvmmsg),
        DENY_SYS(ioctl),DENY_SYS(close_range),DENY_SYS(ptrace),
        DENY_SYS(unshare),DENY_SYS(setns),DENY_SYS(execve),DENY_SYS(open),
        DENY_SYS(openat),DENY_SYS(openat2),DENY_SYS(creat),DENY_SYS(fcntl),
        J(SYS_close,0,4), ARG(WORK_FD,0), S(nr),
        J(SYS_dup2,0,4), ARG(WORK_FD,1), S(nr),
        J(SYS_dup3,0,4), ARG(WORK_FD,1), S(nr),
        J(SYS_execveat,0,7), S(args[0]),J(WORK_FD,1,0),DENY,
            S(args[4]),J(AT_EMPTY_PATH,1,0),DENY,ALLOW,ALLOW
    };
    struct sock_fprog p={(unsigned short)(sizeof code/sizeof *code),code};
    return syscall(SYS_prctl,PR_SET_NO_NEW_PRIVS,1,0,0,0) || syscall(SYS_prctl,PR_SET_SECCOMP,SECCOMP_MODE_FILTER,&p,0,0);
}
static void __attribute__((constructor)) setup(void)
{
    const char *s=getenv("VELC_WATCH_FIXTURE_FD");
    if (!s || !*s) _exit(100);
    unsigned fd=0;
    while (*s>='0' && *s<='9' && fd<=1024) fd=10*fd+(unsigned)(*s++-'0');
    if (*s || fd<3 || fd>1024) _exit(101);
    if (fd!=WORK_FD && (dup2((int)fd,WORK_FD)!=WORK_FD || close((int)fd))) _exit(102);
    if (seal()) _exit(103);
    char *args[]={"invalid-fixture",NULL};
    char *env[]={0};
    if (syscall(SYS_execveat,WORK_FD-1,"",args,env,AT_EMPTY_PATH)!=-1 || errno!=EPERM) _exit(104);
    if (syscall(SYS_execveat,WORK_FD,"",args,env,0)!=-1 || errno!=EPERM) _exit(105);
    if (syscall(SYS_execve,"",args,env)!=-1 || errno!=EPERM) _exit(106);
    if (syscall(SYS_openat,AT_FDCWD,"",0,0)!=-1 || errno!=EPERM) _exit(107);
    if (syscall(SYS_close,WORK_FD)!=-1 || errno!=EPERM) _exit(108);
}
int __wrap_system(const char *line)
{
    static int frames;
    if (strcmp(line,"fixture-command emit") || frames>=2) _exit(109);
    pid_t pid=fork();
    if (pid<0) _exit(110);
    if (!pid) {
        char *args[]={"fixture-command","emit",NULL};
        char *env[]={0};
        syscall(SYS_execveat,WORK_FD,"",args,env,AT_EMPTY_PATH);
        _exit(111);
    }
    int status;
    pid_t got;
    do { got=waitpid(pid,&status,0); } while(got<0 && errno==EINTR);
    if (got!=pid || !WIFEXITED(status) || WEXITSTATUS(status)!=0) _exit(112);
    if (++frames==2) _exit(0);
    return 0;
}

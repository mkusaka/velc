#define _GNU_SOURCE
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>

/* Observes attempted assembly syscalls directly. This test is single-threaded;
   a trapped uncontended wake is a no-op and a trapped gettid returns the task's
   real ID, fetched before arming. Never use these runs for performance. */
static volatile sig_atomic_t tids, wakes, tid;
static void report(int signo,siginfo_t *si,void *context){
    (void)signo;
    ucontext_t *u=context;
    if(si->si_syscall==SYS_gettid){++tids;u->uc_mcontext.gregs[REG_RAX]=tid;}
    else if(si->si_syscall==SYS_futex){++wakes;u->uc_mcontext.gregs[REG_RAX]=0;}
    else _Exit(99);
}
static void arm(void){
    tid=(sig_atomic_t)syscall(SYS_gettid);
    struct sigaction sa={0};
    sa.sa_sigaction=report;sa.sa_flags=SA_SIGINFO;
    if(sigemptyset(&sa.sa_mask)||sigaction(SIGSYS,&sa,0))_Exit(81);
    struct sock_filter code[]={
        BPF_STMT(BPF_LD|BPF_W|BPF_ABS,offsetof(struct seccomp_data,arch)),
        BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,AUDIT_ARCH_X86_64,1,0),
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_KILL_PROCESS),
        BPF_STMT(BPF_LD|BPF_W|BPF_ABS,offsetof(struct seccomp_data,nr)),
        BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,SYS_gettid,0,1),
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_TRAP),
        BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,SYS_futex,0,3),
        BPF_STMT(BPF_LD|BPF_W|BPF_ABS,offsetof(struct seccomp_data,args[1])),
        BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,129,0,1),
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_TRAP),
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_ALLOW)
    };
    struct sock_fprog filter={.len=(unsigned short)(sizeof code/sizeof code[0]),.filter=code};
    if(syscall(SYS_prctl,PR_SET_NO_NEW_PRIVS,1,0,0,0)||syscall(SYS_prctl,PR_SET_SECCOMP,SECCOMP_MODE_FILTER,&filter,0,0)){
        perror("seccomp test");
        _Exit(82);
    }
}
int main(int argc,char **argv){
    if(argc!=3)return 2;
    int writing=strcmp(argv[1],"write")==0;
    FILE *f=fopen(argv[2],writing?"wb":"rb");
    if(!f)return 3;
    arm();
    unsigned sum=0;
    for(int i=0;i<4096;++i){
        int c=writing?fputc(i&255,f):fgetc(f);
        if(c<0)return 4;
        sum+=(unsigned)c;
    }
    int t=tids,w=wakes;
    if(fclose(f))return 5;
    printf("sum=%u gettid=%d FUTEX_WAKE_PRIVATE=%d\n",sum,t,w);
    return 0;
}

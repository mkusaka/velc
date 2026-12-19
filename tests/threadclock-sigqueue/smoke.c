#define _GNU_SOURCE
#include <unistd.h>
#include <pthread.h>
#include <signal.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/signalfd.h>
#include <sys/wait.h>
#include <time.h>
#define REQ(x) do {if(!(x)){fprintf(stderr,"owned sig/clock line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int cpu_encoding(int tid) { return (int)((-(uint32_t)tid-1u)*8u+6u); }
static int cpu_sample(clockid_t id) {
    struct timespec t={0};
    return clock_gettime(id,&t)==0 && t.tv_sec>=0 && t.tv_nsec>=0 && t.tv_nsec<1000000000L;
}
struct Task {
    pthread_mutex_t lock;
    pthread_cond_t cond;
    int ready,done,tid,status;
    clockid_t id;
};
static void *worker(void *p){
    struct Task *t=p;
    if(pthread_mutex_lock(&t->lock))return p;
    t->tid=(int)gettid();
    errno=81;
    t->status=pthread_getcpuclockid(pthread_self(),&t->id)==0 &&
        t->id==cpu_encoding(t->tid) && errno==81 && cpu_sample(t->id);
    t->ready=1;
    if(pthread_cond_signal(&t->cond))return p;
    while(!t->done)if(pthread_cond_wait(&t->cond,&t->lock))return p;
    return pthread_mutex_unlock(&t->lock)?p:NULL;
}
static int clocks(void){
    struct Task t={.lock=PTHREAD_MUTEX_INITIALIZER,.cond=PTHREAD_COND_INITIALIZER};
    pthread_t thread;
    clockid_t self=0,other=0;
    errno=80;
    REQ(!pthread_getcpuclockid(pthread_self(),&self) && errno==80 &&
        self==cpu_encoding((int)gettid()) && cpu_sample(self));
    REQ(!pthread_create(&thread,NULL,worker,&t) && !pthread_mutex_lock(&t.lock));
    while(!t.ready)REQ(!pthread_cond_wait(&t.cond,&t.lock));
    errno=82;
    REQ(t.status && !pthread_getcpuclockid(thread,&other) && errno==82 &&
        other==t.id && other!=self && cpu_sample(other));
    t.done=1;
    void *result;
    REQ(!pthread_cond_signal(&t.cond) && !pthread_mutex_unlock(&t.lock) &&
        !pthread_join(thread,&result) && !result &&
        !pthread_cond_destroy(&t.cond) && !pthread_mutex_destroy(&t.lock));
    return 0;
}
static int queued(void){
    const int rt=SIGRTMIN+1;
    sigset_t hold, previous, one;
    uint64_t before=0,after=0;
    int local=17;
    union sigval integer={.sival_int=-287454021}, pointer={.sival_ptr=&local};
    REQ(!sigemptyset(&hold)&&!sigaddset(&hold,rt)&&!sigaddset(&hold,SIGUSR1));
    REQ(!pthread_sigmask(SIG_BLOCK,&hold,&previous));
    REQ(!syscall(14L,2L,0L,&before,8L));
    errno=74;
    REQ(!sigqueue(getpid(),0,integer) && errno==74);
    REQ(sigqueue(getpid(),-1,integer)==-1 && errno==EINVAL);
    REQ(!syscall(14L,2L,0L,&after,8L) && after==before);
    REQ(!sigemptyset(&one)&&!sigaddset(&one,rt));
    int fd=signalfd(-1,&one,SFD_CLOEXEC|SFD_NONBLOCK);
    REQ(fd>=0);
    errno=75;
    REQ(!sigqueue(getpid(),rt,integer) && errno==75 &&
        !sigqueue(getpid(),rt,pointer) && errno==75);
    struct signalfd_siginfo q[2];
    REQ(read(fd,q,sizeof q)==sizeof q && q[0].ssi_signo==(unsigned)rt &&
        q[1].ssi_signo==(unsigned)rt && q[0].ssi_code==SI_QUEUE && q[1].ssi_code==SI_QUEUE &&
        q[0].ssi_pid==(uint32_t)getpid() && q[1].ssi_pid==(uint32_t)getpid() &&
        q[0].ssi_uid==(uint32_t)getuid() && q[1].ssi_uid==(uint32_t)getuid() &&
        q[0].ssi_int==integer.sival_int && q[1].ssi_ptr==(uintptr_t)&local);
    REQ(read(fd,q,sizeof q)==-1 && errno==EAGAIN && !close(fd));
    REQ(!sigemptyset(&one)&&!sigaddset(&one,SIGUSR1));
    REQ(!sigqueue(getpid(),SIGUSR1,pointer));
    siginfo_t si;
    memset(&si,0xA3,sizeof si);
    REQ(sigwaitinfo(&one,&si)==SIGUSR1 && si.si_signo==SIGUSR1 && si.si_code==SI_QUEUE &&
        si.si_errno==0&& si.si_pid==getpid() && si.si_uid==getuid() && si.si_value.sival_ptr==&local);
    REQ(!syscall(14L,2L,0L,&after,8L) && after==before);
    REQ(!pthread_sigmask(SIG_SETMASK,&previous,NULL));
    return 0;
}
int main(void){
    int status;
    pid_t pid=fork();
    REQ(pid>=0);
    if(pid==0)_exit(queued()||clocks());
    REQ(waitpid(pid,&status,0)==pid && WIFEXITED(status) && WEXITSTATUS(status)==0);
    puts("self-signal payload/mask and live owned pthread CPU clock IDs passed");
    return 105;
}

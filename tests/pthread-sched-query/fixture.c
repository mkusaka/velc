#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <unistd.h>

#define CHECK(a) do { if (!(a)) {fprintf(stderr,"sched-read:%d\n",__LINE__);_Exit(92);} } while (0)
struct fixture {pthread_t parent; pid_t parent_tid; atomic_int worker_tid, release;};
static void check(pthread_t target,pid_t tid) {
    // Deliberately keep a user mask set around the read. No signal is sent,
    // and no scheduling or affinity attribute is changed by the fixture.
    sigset_t mask,prior,after;
    CHECK(sigemptyset(&mask)==0 && sigaddset(&mask,SIGUSR1)==0);
    CHECK(pthread_sigmask(SIG_BLOCK,&mask,&prior)==0);
    struct sched_param got={.sched_priority=-888}, expected={.sched_priority=-999};
    struct {int pre, policy, post;} out={51,-777,59};
    errno=ERANGE;
    CHECK(pthread_getschedparam(target,&out.policy,&got)==0 && errno==ERANGE);
    CHECK(out.pre==51 && out.post==59);
    CHECK(syscall(SYS_sched_getparam,tid,&expected)==0 && got.sched_priority==expected.sched_priority);
    CHECK(out.policy==syscall(SYS_sched_getscheduler,tid) && out.policy>=0);
    CHECK(pthread_sigmask(SIG_SETMASK,NULL,&after)==0 && sigismember(&after,SIGUSR1)==1);
    CHECK(pthread_sigmask(SIG_SETMASK,&prior,NULL)==0);
}
static void *child(void *arg) {
    struct fixture *d=arg;
    const pid_t tid=gettid();CHECK(tid>0);
    check(pthread_self(),tid); check(d->parent,d->parent_tid);
    atomic_store(&d->worker_tid,tid);
    while(!atomic_load(&d->release)) sched_yield();
    return d;
}
int main(void) {
    struct fixture d={.parent=pthread_self(),.parent_tid=gettid()};
    CHECK(d.parent_tid>0);
    check(d.parent,d.parent_tid);
    pthread_t worker;
    CHECK(pthread_create(&worker,NULL,child,&d)==0);
    int tid;
    while(!(tid=atomic_load(&d.worker_tid))) sched_yield();
    CHECK(tid!=d.parent_tid);
    check(worker,tid);
    atomic_store(&d.release,1);
    void *out=NULL;CHECK(pthread_join(worker,&out)==0 && out==&d);
    puts("PASS four owner/live scheduling queries: writes, policy, signal mask, and errno");
    return 0;
}

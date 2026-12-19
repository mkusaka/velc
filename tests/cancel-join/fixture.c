#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <threads.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <time.h>

uint64_t transport_ticket(void);
int transport_post(pthread_t, uint64_t);
int transport_retired(uint64_t);
struct flow {
    pthread_t target;
    _Atomic int published, go, release, cleanup, busy, target_tid;
    uint64_t ticket;
    int mode, pending;
    void *out;
    int cout;
};
static char seed, value, passed;
static void must(int ok) { if (!ok) abort(); }
static void wait_for(_Atomic int *a) { while(!atomic_load(a)) sched_yield(); }
static void *target(void *arg)
{
    struct flow *f=arg;
    if(f->mode>=5) {
        long tid=syscall(SYS_gettid);
        must(tid>0 && tid<=INT32_MAX);
        atomic_store(&f->target_tid,(int)tid);
    }
    wait_for(&f->release);
    return &value;
}
static void wait_target_dead(struct flow *f)
{
    wait_for(&f->target_tid);
    int tid=atomic_load(&f->target_tid);
    atomic_store(&f->release,1);
    struct timespec now, end;
    must(!clock_gettime(CLOCK_MONOTONIC,&end));
    end.tv_sec+=2;
    for (;;) {
        // Signal 0 does not deliver a signal; the TID was supplied by
        // this fixture's own unreaped target, restricted to our process.
        if(syscall(SYS_tgkill,getpid(),tid,0)<0) {
            must(errno==ESRCH);
            return;
        }
        must(!clock_gettime(CLOCK_MONOTONIC,&now));
        must(now.tv_sec<end.tv_sec || (now.tv_sec==end.tv_sec && now.tv_nsec<end.tv_nsec));
        sched_yield();
    }
}
static int ctarget(void *arg)
{
    struct flow *f=arg;
    wait_for(&f->release);
    return 19;
}
static void cleaner(void *arg) { struct flow *f=arg; atomic_fetch_add(&f->cleanup,1); }
static void *joiner(void *arg)
{
    struct flow *f=arg;
    if(f->mode==2 || f->mode==6) must(!pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,0));
    f->ticket=transport_ticket();
    pthread_cleanup_push(cleaner,f);
    atomic_store(&f->published,1);
    wait_for(&f->go);
    errno=EINTR;
    if(f->mode==3) {
        must(pthread_tryjoin_np(f->target,&f->out)==EBUSY && f->out==&seed && errno==EINTR);
        atomic_store(&f->busy,1);
        pthread_testcancel();
        must(!f->pending);
    }
    if (!f->pending || f->mode==2) atomic_store(&f->release,1);
    if(f->mode==1) {
        struct timespec limit;
        must(!clock_gettime(CLOCK_REALTIME,&limit)); limit.tv_sec+=2;
        must(!pthread_timedjoin_np(f->target,&f->out,&limit));
    } else if(f->mode>=5) {
        must(!pthread_tryjoin_np(f->target,&f->out));
        if(f->mode==5 && f->pending) {
            fputs("completed tryjoin returned with enabled pending request\n",stderr);
            abort();
        }
    } else if(f->mode==4) {
        must(thrd_join(f->target,&f->cout)==thrd_success);
    } else {
        must(!pthread_join(f->target,&f->out));
    }
    must(errno==EINTR);
    pthread_cleanup_pop(0);
    return &passed;
}
static void run(int mode, int pending)
{
    struct flow f={.mode=mode,.pending=pending,.out=&seed,.cout=-9};
    pthread_t caller;
    if(mode==4) must(thrd_create(&f.target,ctarget,&f)==thrd_success);
    else must(!pthread_create(&f.target,0,target,&f));
    if(mode>=5) wait_target_dead(&f);
    must(!pthread_create(&caller,0,joiner,&f));
    wait_for(&f.published);
    if(pending) must(!transport_post(caller,f.ticket));
    atomic_store(&f.go,1);
    void *r=0;
    must(!pthread_join(caller,&r));
    if(pending) must(!transport_retired(f.ticket));
    if(mode==3) must(atomic_load(&f.busy)==1);
    if(pending && mode!=2 && mode!=6) {
        must(r==PTHREAD_CANCELED && f.out==&seed && f.cout==-9 && atomic_load(&f.cleanup)==1);
        atomic_store(&f.release,1);
        if(mode==4) { int status=-1; must(thrd_join(f.target,&status)==thrd_success && status==19); }
        else { void *out=0; must(!pthread_join(f.target,&out) && out==&value); }
    } else {
        must(r==&passed && !atomic_load(&f.cleanup));
        if(mode==4) must(f.cout==19); else must(f.out==&value);
    }
}
int main(int argc, char **argv)
{
    (void)argv;
    for(int mode=0;mode<7;mode++) run(mode,0);
    puts("PASS join neutral plus live and completed tryjoin");
    if(argc==1) {
        run(5,1); /* The already-dead target cannot block the baseline. */
        run(1,1);
        for(int mode=0;mode<7;mode++) if(mode!=1 && mode!=5) run(mode,1);
        puts("PASS join entry pending; no claim/output before caller cleanup");
    }
    return 0;
}

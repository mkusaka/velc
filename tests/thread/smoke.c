// One object per test, linked to actual musl and velc, no clone/TLS shims.
#define _GNU_SOURCE
#include <pthread.h>
#include <threads.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <unistd.h>
#include <sys/syscall.h>
#include <sys/resource.h>
#include <stdatomic.h>

#define STR2(x) #x
#define STR(x) STR2(x)
#define CHECK(c) do { if (!(c)) { static const char text[] = "thread check failed at " STR(__LINE__) ": " #c "\n"; \
    (void)write(2,text,sizeof text-1); _Exit(70); } } while (0)

enum { WORKERS = 8, ROUNDS = 12 };
static _Thread_local _Alignas(256) uint64_t pristine[3] = { 54321, 12345, 807 };
static _Thread_local _Alignas(512) unsigned char scratch[937];
static _Thread_local volatile sig_atomic_t notified;
static atomic_int ready,go,cleaned;
static pthread_key_t user_key;
static pthread_t main_identity;
static _Alignas(4096) char custom[128*1024];
static volatile unsigned char canary[8];

typedef struct {
    int i;
    pthread_t self;
    uintptr_t base, err, dtv, image;
    int tid;
    int needs_signal;
} Task;
static void handler(int signal) {
    if (signal == SIGUSR1) notified = 1;
}
static void destroyed(void *ptr) {
    CHECK(ptr && pthread_getspecific(user_key)==NULL);
    int key=(int)(uintptr_t)ptr;
    CHECK(key>0 && key<=WORKERS);
    CHECK(pristine[0]==(uint64_t)key);
    atomic_fetch_add(&cleaned,1);
}
static void identity(Task *out) {
    uintptr_t p;
    __asm__ __volatile__("mov %%fs:0,%0" : "=r"(p));
    uintptr_t *dtv = *(uintptr_t **)(p + 8);
    CHECK((uintptr_t)pthread_self()==p && dtv && dtv[0]>=1);
    CHECK((uintptr_t)&errno==p+52);
    CHECK((uintptr_t)pristine>=dtv[1] && (uintptr_t)scratch>=dtv[1]);
    CHECK((uintptr_t)pristine%256==0 && (uintptr_t)scratch%512==0);
    CHECK((uintptr_t)pristine+sizeof pristine<=p && (uintptr_t)scratch+sizeof scratch<=p);
    CHECK(*(int *)(p+48)==syscall(SYS_gettid));
    for (int i=0; i<8; ++i) CHECK(((volatile unsigned char *)p)[40+i]==canary[i]);
    out->base=(uintptr_t)pristine; out->err=(uintptr_t)&errno;
    out->dtv=(uintptr_t)dtv; out->image=dtv[1];
    out->tid=(int)syscall(SYS_gettid); out->self=pthread_self();
}
static void *worker(void *ptr) {
    Task *t=ptr;
    CHECK(!pthread_equal(pthread_self(),main_identity));
    CHECK(errno==0 && pristine[0]==54321 && pristine[1]==12345 && pristine[2]==807);
    for (unsigned i=0; i<sizeof scratch; ++i) CHECK(scratch[i]==0);
    identity(t);
    if (t->i==1) {
        uintptr_t local=(uintptr_t)&t;
        CHECK(local>=(uintptr_t)custom && local<(uintptr_t)(custom+sizeof custom));
    }
    sigset_t mask;
    CHECK(!pthread_sigmask(SIG_SETMASK,NULL,&mask) && sigismember(&mask,SIGUSR2));
    errno=100+t->i;
    CHECK(!pthread_getspecific(user_key));
    CHECK(!pthread_setspecific(user_key,(void *)(uintptr_t)t->i));
    pristine[0]=t->i;
    scratch[888]=(unsigned char)t->i;
    atomic_fetch_add(&ready,1);
    while (!atomic_load(&go)) thrd_yield();
    while (t->needs_signal && !notified) thrd_yield();
    CHECK(errno==100+t->i && pristine[0]==(uint64_t)t->i && scratch[888]==t->i);
    CHECK(notified==t->needs_signal);
    CHECK(pthread_getspecific(user_key)==(void *)(uintptr_t)t->i);
    if (t->i%2) pthread_exit(t);
    return t;
}
static int c11entry(void *ptr) {
    CHECK(pristine[0]==54321 && !scratch[888]);
    CHECK(thrd_equal(thrd_current(),thrd_current()));
    CHECK(!thrd_sleep(&(struct timespec){0,1},NULL));
    if (ptr) thrd_exit(-123);
    return -246;
}
static atomic_int detached_tid,done;
static void *detachwork(void *ptr) {
    atomic_store(&detached_tid,(int)syscall(SYS_gettid));
    while (!atomic_load(&go)) thrd_yield();
    CHECK(!scratch[888] && pristine[0]==54321);
    atomic_store(&done,1);
    return ptr;
}
static void detachment(int already) {
    atomic_store(&detached_tid,0);
    atomic_store(&done,0);
    atomic_store(&go,0);
    pthread_attr_t attr;
    CHECK(!pthread_attr_init(&attr));
    if (already) CHECK(!pthread_attr_setdetachstate(&attr,PTHREAD_CREATE_DETACHED));
    pthread_t t;
    CHECK(!pthread_create(&t,&attr,detachwork,NULL));
    while (!atomic_load(&detached_tid)) thrd_yield();
    if (!already) CHECK(!pthread_detach(t));
    CHECK(!pthread_attr_destroy(&attr));
    atomic_store(&go,1);
    while (!atomic_load(&done)) thrd_yield();
    while (!syscall(SYS_tgkill,getpid(),atomic_load(&detached_tid),0)) thrd_yield();
    CHECK(errno==ESRCH);
}

int main(void) {
    Task initial;
    main_identity=pthread_self();
    for (int i=0; i<8; ++i) canary[i]=((volatile unsigned char *)main_identity)[40+i];
    identity(&initial);
    CHECK(!pthread_key_create(&user_key,destroyed));
    struct sigaction action={.sa_handler=handler};
    CHECK(!sigaction(SIGUSR1,&action,NULL));
    sigset_t block;
    CHECK(!sigemptyset(&block) && !sigaddset(&block,SIGUSR2));
    CHECK(!pthread_sigmask(SIG_BLOCK,&block,NULL));
    pthread_attr_t custom_attr;
    CHECK(!pthread_attr_init(&custom_attr));
    CHECK(!pthread_attr_setstack(&custom_attr,custom,sizeof custom));
    pristine[0]=999;
    scratch[888]=254;
    for (int round=0; round<ROUNDS; ++round) {
        Task tasks[WORKERS];
        pthread_t thread[WORKERS];
        atomic_store(&ready,0);
        atomic_store(&go,0);
        errno=205;
        for (int i=0; i<WORKERS; ++i) {
            tasks[i]=(Task){.i=i+1,.needs_signal=(round%WORKERS==i)};
            CHECK(!pthread_create(thread+i,i==0?&custom_attr:NULL,worker,tasks+i));
        }
        while (atomic_load(&ready)!=WORKERS) thrd_yield();
        for (int i=0;i<WORKERS;++i) {
            CHECK(tasks[i].self==thread[i] && tasks[i].base!=initial.base && tasks[i].err!=initial.err);
            CHECK(tasks[i].dtv!=initial.dtv && tasks[i].image!=initial.image);
            for (int j=0;j<i;++j) {
                CHECK(tasks[i].tid!=tasks[j].tid && tasks[i].base!=tasks[j].base);
                CHECK(tasks[i].err!=tasks[j].err && tasks[i].image!=tasks[j].image);
            }
            CHECK(pthread_tryjoin_np(thread[i],NULL)==EBUSY);
            CHECK(pthread_timedjoin_np(thread[i],NULL,&(struct timespec){0,0})==ETIMEDOUT);
            CHECK(!pthread_kill(thread[i],tasks[i].needs_signal?SIGUSR1:0));
        }
        CHECK(errno==205 && pristine[0]==999 && scratch[888]==254 && !notified);
        atomic_store(&go,1);
        for (int i=WORKERS-1;i>=0;--i) {
            void *answer=NULL;
            CHECK(!pthread_join(thread[i],&answer));
            CHECK(answer==tasks+i);
        }
        CHECK(atomic_load(&cleaned)==(round+1)*WORKERS);
        CHECK(!pthread_getspecific(user_key));
    }
    CHECK(!pthread_attr_destroy(&custom_attr) && !pthread_key_delete(user_key));
    int value;
    thrd_t a,b;
    CHECK(thrd_create(&a,c11entry,NULL)==thrd_success);
    CHECK(thrd_create(&b,c11entry,&a)==thrd_success);
    CHECK(thrd_join(a,&value)==thrd_success && value==-246);
    CHECK(thrd_join(b,&value)==thrd_success && value==-123);
    // Cap virtual address growth: per-thread maps must not accumulate.
    struct rlimit cap;
    CHECK(!getrlimit(RLIMIT_AS,&cap));
    if (cap.rlim_cur>32*1024*1024) cap.rlim_cur=32*1024*1024;
    CHECK(!setrlimit(RLIMIT_AS,&cap));
    for (int i=0;i<320;++i) detachment(i&1);
    static const char ok[]="native TLS, join, signal, exit, C11 and detach passed\n";
    CHECK(write(1,ok,sizeof ok-1)==(ssize_t)(sizeof ok-1));
    return 50;
}

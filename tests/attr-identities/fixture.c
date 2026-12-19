#define _GNU_SOURCE
#include <pthread.h>
#include <threads.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#define CHECK(x) do{if(!(x))return __LINE__;}while(0)
#define FRAME(T, n) struct {uint32_t before; T value; uint32_t after;} n
#define MARK(n) do {                                                                   \
    memset(&(n),0xa5,sizeof(n));                                                       \
    (n).before=UINT32_C(0x1245789a); (n).after=UINT32_C(0xfdb97531);                       \
} while(0)
#define KEPT(n) CHECK((n).before==UINT32_C(0x1245789a)&&(n).after==UINT32_C(0xfdb97531))

int main(void)
{
    void (*volatile ids[])(void)={
        (void(*)(void))pthread_attr_init,(void(*)(void))pthread_getattr_default_np,
        (void(*)(void))pthread_attr_destroy,
        (void(*)(void))pthread_barrierattr_init,(void(*)(void))pthread_barrierattr_destroy,
        (void(*)(void))pthread_condattr_init,(void(*)(void))pthread_condattr_destroy,
        (void(*)(void))pthread_mutexattr_init,(void(*)(void))pthread_mutexattr_destroy,
        (void(*)(void))pthread_rwlock_destroy,(void(*)(void))pthread_rwlockattr_destroy,
        (void(*)(void))cnd_destroy,(void(*)(void))mtx_destroy,
    };
    for(unsigned i=0;i<sizeof ids/sizeof *ids;i++)
        for(unsigned j=0;j<i;j++)CHECK(ids[i]!=ids[j]);
    FRAME(pthread_attr_t, a); FRAME(pthread_attr_t, d);
    MARK(a); MARK(d);
    CHECK(!pthread_attr_init(&a.value)&&!pthread_getattr_default_np(&d.value));
    CHECK(!memcmp(&a.value,&d.value,sizeof a.value));
    size_t size=0,guard=0;
    int got=-99;
    CHECK(!pthread_attr_getstacksize(&a.value,&size)&&size>=131072);
    CHECK(!pthread_attr_getguardsize(&d.value,&guard)&&guard>=8192);
    CHECK(!pthread_attr_getdetachstate(&a.value,&got)&&got==PTHREAD_CREATE_JOINABLE);
    CHECK(!pthread_attr_getinheritsched(&d.value,&got)&&got==PTHREAD_INHERIT_SCHED);
    struct sched_param sched={.sched_priority=-99};
    CHECK(!pthread_attr_getschedparam(&d.value,&sched)&&sched.sched_priority==0);
    CHECK(!pthread_attr_destroy(&a.value)&&!pthread_attr_destroy(&d.value));
    KEPT(a); KEPT(d);

    FRAME(pthread_barrierattr_t, b); FRAME(pthread_condattr_t, c); FRAME(pthread_mutexattr_t, m);
    MARK(b); MARK(c); MARK(m);
    CHECK(!pthread_barrierattr_init(&b.value)&&!pthread_condattr_init(&c.value)&&!pthread_mutexattr_init(&m.value));
    const unsigned char zero[4]={0};
    _Static_assert(sizeof b.value==4 && sizeof c.value==4 && sizeof m.value==4,"LP64 attr words");
    CHECK(!memcmp(&b.value,zero,4)&&!memcmp(&c.value,zero,4)&&!memcmp(&m.value,zero,4));
    CHECK(!pthread_barrierattr_getpshared(&b.value,&got)&&got==PTHREAD_PROCESS_PRIVATE);
    CHECK(!pthread_condattr_getpshared(&c.value,&got)&&got==PTHREAD_PROCESS_PRIVATE);
    CHECK(!pthread_mutexattr_getpshared(&m.value,&got)&&got==PTHREAD_PROCESS_PRIVATE);
    CHECK(!pthread_mutexattr_gettype(&m.value,&got)&&got==PTHREAD_MUTEX_NORMAL);
    CHECK(!pthread_mutexattr_getrobust(&m.value,&got)&&got==PTHREAD_MUTEX_STALLED);
    CHECK(!pthread_mutexattr_getprotocol(&m.value,&got)&&got==PTHREAD_PRIO_NONE);
    clockid_t clk=-99;
    CHECK(!pthread_condattr_getclock(&c.value,&clk)&&clk==CLOCK_REALTIME);
    CHECK(!pthread_condattr_setclock(&c.value,CLOCK_MONOTONIC));
    CHECK(!pthread_condattr_setpshared(&c.value,PTHREAD_PROCESS_SHARED));
    CHECK(!pthread_condattr_getclock(&c.value,&clk)&&clk==CLOCK_MONOTONIC);
    CHECK(!pthread_condattr_getpshared(&c.value,&got)&&got==PTHREAD_PROCESS_SHARED);
    CHECK(!pthread_condattr_destroy(&c.value));
    CHECK(!pthread_condattr_init(&c.value)&&!memcmp(&c.value,zero,4));
    CHECK(!pthread_condattr_getclock(&c.value,&clk)&&clk==CLOCK_REALTIME);
    CHECK(!pthread_condattr_getpshared(&c.value,&got)&&got==PTHREAD_PROCESS_PRIVATE);
    CHECK(!pthread_barrierattr_destroy(&b.value)&&!pthread_condattr_destroy(&c.value)&&!pthread_mutexattr_destroy(&m.value));
    KEPT(b); KEPT(c); KEPT(m);

    FRAME(pthread_rwlockattr_t, ra); FRAME(pthread_rwlock_t, rw);
    FRAME(mtx_t, mx); FRAME(cnd_t, cv);
    MARK(ra); MARK(rw); MARK(mx); MARK(cv);
    CHECK(!pthread_rwlockattr_init(&ra.value)&&!pthread_rwlock_init(&rw.value,&ra.value));
    CHECK(!pthread_rwlockattr_destroy(&ra.value)&&!pthread_rwlock_destroy(&rw.value));
    CHECK(mtx_init(&mx.value,mtx_plain)==thrd_success&&cnd_init(&cv.value)==thrd_success);
    mtx_destroy(&mx.value); cnd_destroy(&cv.value);
    KEPT(ra); KEPT(rw); KEPT(mx); KEPT(cv);
    puts("native thread attribute images and 13 distinct lifecycle identities passed");
    return 0;
}

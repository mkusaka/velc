#define _GNU_SOURCE
#include <threads.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <stdint.h>
#include <errno.h>
#include <unistd.h>
#include <limits.h>
#define STR2(x) #x
#define STR(x) STR2(x)
#define CHECK(c) do{if(!(c)){static const char text[]="C11 thread check at " STR(__LINE__) ": " #c "\n"; \
 (void)write(2,text,sizeof text-1);_Exit(71);}}while(0)
static once_flag initialized=ONCE_FLAG_INIT;
static tss_t key;
static mtx_t mutex;
static cnd_t cond;
static int ready,release,token;
static atomic_int init_count,finished;
static void once(void) { atomic_fetch_add(&init_count,1); token=1129; }
static void dtor(void *v) {
    CHECK(v && tss_get(key)==NULL);
    atomic_fetch_add(&finished,1);
}
static int worker(void *v) {
    CHECK(tss_set(key,v)==thrd_success);
    call_once(&initialized,once);
    CHECK(token==1129);
    CHECK(mtx_lock(&mutex)==thrd_success);
    CHECK(tss_get(key)==v);
    ++ready;
    CHECK(cnd_broadcast(&cond)==thrd_success);
    while (!release) CHECK(cnd_wait(&cond,&mutex)==thrd_success);
    CHECK(mtx_unlock(&mutex)==thrd_success);
    return -(int)(uintptr_t)v;
}
static int contender(void *arg) {
    struct timespec old={0,0};
    CHECK(!arg);
    CHECK(mtx_trylock(&mutex)==thrd_busy);
    CHECK(mtx_timedlock(&mutex,&old)==thrd_timedout);
    return INT_MIN;
}
int main(void) {
    _Static_assert(sizeof(mtx_t)==40 && _Alignof(mtx_t)==8, "mtx");
    _Static_assert(sizeof(cnd_t)==48 && _Alignof(cnd_t)==8, "cnd");
    _Static_assert(sizeof(thrd_t)==8 && sizeof(tss_t)==4 && sizeof(once_flag)==4,"keys");
    CHECK(tss_create(&key,dtor)==thrd_success);
    CHECK(cnd_init(&cond)==thrd_success);
    CHECK(mtx_init(&mutex,mtx_timed)==thrd_success);
    CHECK(mtx_lock(&mutex)==thrd_success);
    // No potential notifier can race the timeout.
    struct timespec old={0,0};
    CHECK(cnd_timedwait(&cond,&mutex,&old)==thrd_timedout);
    thrd_t t[8]; int answer;
    CHECK(!thrd_create(t,contender,NULL));
    CHECK(!thrd_join(*t,&answer)&&answer==INT_MIN);
    CHECK(!mtx_unlock(&mutex));
    for (int i=0;i<8;++i) CHECK(!thrd_create(t+i,worker,(void *)(uintptr_t)(i+1)));
    CHECK(!mtx_lock(&mutex));
    while (ready!=8) CHECK(!cnd_wait(&cond,&mutex));
    release=1;
    CHECK(!cnd_signal(&cond));
    CHECK(!cnd_broadcast(&cond));
    CHECK(!mtx_unlock(&mutex));
    for (int i=0;i<8;++i) CHECK(!thrd_join(t[i],&answer)&&answer==-i-1);
    CHECK(atomic_load(&init_count)==1 && atomic_load(&finished)==8);
    cnd_destroy(&cond);
    mtx_destroy(&mutex);
    CHECK(!mtx_init(&mutex,mtx_recursive|mtx_timed));
    CHECK(!mtx_lock(&mutex)&&!mtx_trylock(&mutex));
    CHECK(!mtx_unlock(&mutex)&&!mtx_unlock(&mutex));
    mtx_destroy(&mutex);
    tss_delete(key);
    return 52;
}

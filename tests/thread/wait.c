#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <time.h>

_Static_assert(sizeof(pthread_mutex_t)==40 && _Alignof(pthread_mutex_t)==8,"mutex ABI");
_Static_assert(sizeof(pthread_cond_t)==48 && _Alignof(pthread_cond_t)==8,"cond ABI");
typedef void *(*worker_t)(void *);
extern int fixture_spawn(unsigned,worker_t,void *);
extern int fixture_join(unsigned);
#define C(x,n) do{if(!(x))return n;}while(0)
static pthread_mutex_t m=PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t c=PTHREAD_COND_INITIALIZER;
static pthread_cond_t ack=PTHREAD_COND_INITIALIZER;
static pthread_mutex_t counter_mutex=PTHREAD_MUTEX_INITIALIZER;
static int seen,release_first,release_all,awoken,worker_errors;
static volatile unsigned work;

static void *job(void *unused) {
    (void)unused;
    for(int i=0;i<5000;++i) {
        if (pthread_mutex_lock(&counter_mutex)) __builtin_trap();
        ++work;
        if (pthread_mutex_unlock(&counter_mutex)) __builtin_trap();
    }
    if (pthread_mutex_lock(&m)) __builtin_trap();
    ++seen;
    if (pthread_cond_signal(&ack)) __builtin_trap();
    while (!release_first && !release_all) if (pthread_cond_wait(&c,&m)) ++worker_errors;
    if (release_first) release_first=0;
    ++awoken;
    if (pthread_cond_signal(&ack) || pthread_mutex_unlock(&m)) __builtin_trap();
    return 0;
}

int main(void) {
    errno=171;
    pthread_mutexattr_t ma;
    pthread_mutex_t recursive,check;
    C(pthread_mutexattr_init(&ma)==0 && pthread_mutexattr_settype(&ma,PTHREAD_MUTEX_RECURSIVE)==0,101);
    C(pthread_mutex_init(&recursive,&ma)==0 && pthread_mutex_lock(&recursive)==0 &&
      pthread_mutex_trylock(&recursive)==0 && pthread_mutex_unlock(&recursive)==0 &&
      pthread_mutex_unlock(&recursive)==0 && pthread_mutex_unlock(&recursive)==EPERM &&
      pthread_mutex_destroy(&recursive)==0,102);
    C(pthread_mutexattr_settype(&ma,PTHREAD_MUTEX_ERRORCHECK)==0 &&
      pthread_mutex_init(&check,&ma)==0 && pthread_mutex_lock(&check)==0 &&
      pthread_mutex_lock(&check)==EDEADLK && pthread_mutex_trylock(&check)==EBUSY &&
      pthread_mutex_unlock(&check)==0 && pthread_mutex_destroy(&check)==0,103);
    C(pthread_mutex_lock(&m)==0 && pthread_mutex_trylock(&m)==EBUSY,104);
    const struct timespec past={1,0}, invalid={1,-1};
    C(pthread_mutex_timedlock(&m,&past)==ETIMEDOUT && pthread_mutex_timedlock(&m,&invalid)==EINVAL,105);
    C(pthread_cond_timedwait(&c,&m,&invalid)==EINVAL && pthread_mutex_trylock(&m)==EBUSY &&
      pthread_cond_timedwait(&c,&m,&past)==ETIMEDOUT && pthread_mutex_trylock(&m)==EBUSY &&
      pthread_mutex_unlock(&m)==0,106);
    pthread_condattr_t ca; pthread_cond_t mon;
    C(pthread_condattr_init(&ca)==0 && pthread_condattr_setclock(&ca,CLOCK_MONOTONIC)==0 &&
      pthread_cond_init(&mon,&ca)==0,107);
    C(pthread_mutex_lock(&m)==0 && pthread_cond_timedwait(&mon,&m,&past)==ETIMEDOUT &&
      pthread_mutex_unlock(&m)==0 && pthread_cond_destroy(&mon)==0 && errno==171,108);
    for(unsigned round=0;round<12;++round) {
        seen=release_first=release_all=awoken=worker_errors=0;work=0;
        for(unsigned i=0;i<6;++i) C(fixture_spawn(i,job,0)==0,109);
        C(pthread_mutex_lock(&m)==0,110);
        while(seen<6) C(pthread_cond_wait(&ack,&m)==0,111);
        release_first=1;
        C(pthread_cond_signal(&c)==0,112);
        while(awoken<1) C(pthread_cond_wait(&ack,&m)==0,113);
        C(awoken==1,114);
        release_all=1;
        C(pthread_cond_broadcast(&c)==0 && pthread_mutex_unlock(&m)==0,115);
        for(unsigned i=0;i<6;++i) C(fixture_join(i)==0,116);
        C(work==30000 && awoken==6 && worker_errors==0,117);
    }
    C(pthread_cond_destroy(&c)==0 && pthread_cond_destroy(&ack)==0 &&
      pthread_mutex_destroy(&counter_mutex)==0 && pthread_mutex_destroy(&m)==0,118);
    return 43;
}

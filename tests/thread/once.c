#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <errno.h>
#include <sched.h>
#include <sys/syscall.h>
#define sched_yield() ((void)syscall(SYS_sched_yield))
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

_Static_assert(sizeof(pthread_barrier_t)==32 && _Alignof(pthread_barrier_t)==8,"barrier ABI");
_Static_assert(sizeof(pthread_once_t)==4 && sizeof(pthread_spinlock_t)==4,"once-spin ABI");
_Static_assert(sizeof(struct __ptcb)==24 && _Alignof(struct __ptcb)==8,"cleanup ABI");
#define C(x,n) do { if (!(x)) return n; } while (0)
#define N_THREAD 6
#define N_ROUND 1000
static pthread_barrier_t barrier;
static pthread_spinlock_t lock;
static pthread_once_t once=PTHREAD_ONCE_INIT;
static pthread_once_t interrupted=PTHREAD_ONCE_INIT;
static unsigned serial[N_ROUND*2],arrived[N_ROUND],work[N_THREAD],marker;
static _Atomic unsigned init_hits,first_entered,waiter_attempted,can_leave,exit_attempts;
static void initialize(void) {
    atomic_fetch_add_explicit(&init_hits,1,memory_order_relaxed);
    marker=0x12345678;
}
static void leaves_once(void) {
    if (atomic_fetch_add_explicit(&exit_attempts,1,memory_order_relaxed)==0) {
        atomic_store_explicit(&first_entered,1,memory_order_release);
        while (!atomic_load_explicit(&can_leave,memory_order_acquire)) sched_yield();
        pthread_exit((void *)(uintptr_t)77);
    }
}
static void *exit_once(void *arg) {
    if (arg) atomic_store_explicit(&waiter_attempted,1,memory_order_release);
    if (pthread_once(&interrupted,leaves_once)) return (void *)(uintptr_t)99;
    return (void *)(uintptr_t)78;
}
static void check_barrier(int phase) {
    int r=pthread_barrier_wait(&barrier);
    if (r==PTHREAD_BARRIER_SERIAL_THREAD) {
        if (pthread_spin_lock(&lock)) __builtin_trap();
        serial[phase]++;
        if (pthread_spin_unlock(&lock)) __builtin_trap();
    } else if (r) __builtin_trap();
}
static void *worker(void *arg) {
    unsigned id=(unsigned)(uintptr_t)arg;
    if (pthread_once(&once,initialize) || marker!=0x12345678) __builtin_trap();
    for (int k=0;k<N_ROUND;++k) {
        if (pthread_spin_lock(&lock)) __builtin_trap();
        ++arrived[k]; ++work[id];
        if (pthread_spin_unlock(&lock)) __builtin_trap();
        check_barrier(2*k);
        if (arrived[k]!=N_THREAD) __builtin_trap();
        check_barrier(2*k+1);
    }
    return 0;
}

static int shared_spin(void) {
    pthread_spinlock_t *s=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_ANONYMOUS|MAP_SHARED,-1,0);
    if (s==MAP_FAILED || pthread_spin_init(s,PTHREAD_PROCESS_SHARED) || pthread_spin_lock(s)) return 120;
    pid_t p=fork();
    if (p<0) return 121;
    if (!p) _exit(pthread_spin_trylock(s)==EBUSY ? 47 : 48);
    int status;
    if (waitpid(p,&status,0)!=p || !WIFEXITED(status) || WEXITSTATUS(status)!=47) return 122;
    if (pthread_spin_unlock(s) || pthread_spin_trylock(s) || pthread_spin_unlock(s) ||
        pthread_spin_destroy(s) || munmap((void *)s,4096)) return 123;
    return 0;
}
int main(void) {
    pthread_t thread[N_THREAD];
    errno=177;
    C(pthread_barrier_init(&barrier,0,0)==EINVAL && pthread_barrier_init(&barrier,0,0x80000000u)==EINVAL,101);
    C(pthread_barrier_init(&barrier,0,0x7fffffffu)==0 && pthread_barrier_destroy(&barrier)==0,102);
    C(pthread_barrier_init(&barrier,0,1)==0 && pthread_barrier_wait(&barrier)==PTHREAD_BARRIER_SERIAL_THREAD &&
      pthread_barrier_wait(&barrier)==PTHREAD_BARRIER_SERIAL_THREAD && pthread_barrier_destroy(&barrier)==0,103);
    C(pthread_barrier_init(&barrier,0,N_THREAD)==0 && pthread_spin_init(&lock,PTHREAD_PROCESS_PRIVATE)==0,104);
    C(pthread_spin_lock(&lock)==0 && pthread_spin_trylock(&lock)==EBUSY && pthread_spin_unlock(&lock)==0 && errno==177,105);
    C(shared_spin()==0,106);
    for (uintptr_t i=0;i<N_THREAD;++i) C(pthread_create(&thread[i],0,worker,(void *)i)==0,107);
    for (int i=0;i<N_THREAD;++i) C(pthread_join(thread[i],0)==0 && work[i]==N_ROUND,108);
    for (int i=0;i<2*N_ROUND;++i) C(serial[i]==1,109);
    C(atomic_load(&init_hits)==1 && pthread_once(&once,initialize)==0 && atomic_load(&init_hits)==1,110);
    C(pthread_barrier_destroy(&barrier)==0 && pthread_spin_destroy(&lock)==0,111);
    C(pthread_create(&thread[0],0,exit_once,0)==0,112);
    while (!atomic_load_explicit(&first_entered,memory_order_acquire)) sched_yield();
    C(pthread_create(&thread[1],0,exit_once,(void *)(uintptr_t)1)==0,113);
    while (!atomic_load_explicit(&waiter_attempted,memory_order_acquire)) sched_yield();
    for (int i=0;i<100;++i) sched_yield();
    atomic_store_explicit(&can_leave,1,memory_order_release);
    void *first=0,*second=0;
    C(pthread_join(thread[0],&first)==0 && (uintptr_t)first==77,114);
    C(pthread_join(thread[1],&second)==0 && (uintptr_t)second==78,115);
    C(pthread_once(&interrupted,leaves_once)==0 && atomic_load(&exit_attempts)==2,116);
    return 45;
}

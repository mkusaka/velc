#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <semaphore.h>
#include <stdio.h>
#include <time.h>

// Test-only --wrap records calls to the public alias without changing its
// behavior. musl's semaphore calls the public symbol, its condition uses the
// hidden one. This checks archive linking, not arbitrary DSO interposition.
static int calls;
void __real_pthread_testcancel(void);
void __wrap_pthread_testcancel(void) { calls++;__real_pthread_testcancel(); }
int main(void) {
    sem_t sem; int value=-1;
    pthread_cond_t c=PTHREAD_COND_INITIALIZER;
    pthread_mutex_t m=PTHREAD_MUTEX_INITIALIZER;
    struct timespec t={0,0};
    if (sem_init(&sem,0,2) || sem_wait(&sem) || calls!=1) return 1;
    if (sem_timedwait(&sem,&t) || calls!=2 || sem_getvalue(&sem,&value) || value) return 2;
    if (pthread_mutex_lock(&m) || pthread_cond_timedwait(&c,&m,&t)!=ETIMEDOUT || calls!=2) return 3;
    if (pthread_mutex_unlock(&m) || pthread_cond_destroy(&c) || pthread_mutex_destroy(&m) || sem_destroy(&sem)) return 4;
    puts("archive public semaphore and hidden condition checkpoint bindings");return 0;
}

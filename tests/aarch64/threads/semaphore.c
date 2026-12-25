/* Threads pass tokens through few semaphores in every way a wait can end.
   A lost wakeup hangs, a lost or invented token changes the totals. */
#include <errno.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <time.h>
#include <unistd.h>

enum { POSTERS = 4, WAITERS = 6, ROUNDS = 60000 };
static sem_t work, room;
static long taken, left, odd;
#define ADD(x, n) __atomic_add_fetch(&(x), n, __ATOMIC_SEQ_CST)

static void *producer(void *arg) {
    for (int i = 0; i < ROUNDS; i++) {
        while (sem_wait(&room)) if (errno != EINTR) ADD(odd, 1);
        if (sem_post(&work)) ADD(odd, 1);
    }
    return arg;
}
static void *consumer(void *arg) {
    long kind = (long)arg;
    for (unsigned i = 0; ADD(left, 0) > 0; i++) {
        struct timespec t;
        clock_gettime(CLOCK_REALTIME, &t);
        t.tv_nsec += 20000;
        if (t.tv_nsec >= 1000000000) t.tv_nsec -= 1000000000, t.tv_sec++;
        int r = kind == 0 ? sem_trywait(&work) : kind < 4 ? sem_timedwait(&work, &t) : sem_wait(&work);
        if (r) {
            if (errno != EAGAIN && errno != ETIMEDOUT && errno != EINTR) ADD(odd, 1);
            continue;
        }
        if (ADD(left, 0) <= 0) break; /* the token that ends a thread */
        ADD(taken, 1);
        if (ADD(left, -1) == 0)
            for (int k = 0; k < WAITERS; k++) sem_post(&work);
        sem_post(&room);
    }
    return arg;
}
int main(void) {
    alarm(100);
    for (int depth = 1; depth <= 16; depth *= 4) {
        pthread_t t[POSTERS + WAITERS];
        taken = 0, left = (long)POSTERS * ROUNDS;
        sem_init(&work, 0, 0);
        sem_init(&room, 0, depth);
        for (long i = 0; i < POSTERS; i++) pthread_create(t + i, 0, producer, 0);
        for (long i = 0; i < WAITERS; i++) pthread_create(t + POSTERS + i, 0, consumer, (void *)i);
        for (int i = 0; i < POSTERS + WAITERS; i++) pthread_join(t[i], 0);
        int v;
        sem_getvalue(&room, &v);
        printf("depth %d taken %ld room %d odd %ld\n", depth, (long)taken, v, (long)odd);
    }
}

/* Threads pass tokens through few semaphores in every way a wait can end.
   A lost wakeup hangs, a lost or invented token changes the totals. Before that a wait
   with a deadline goes on after a handler with SA_RESTART, and semaphores work on a
   kernel that does not know FUTEX_PRIVATE_FLAG. */
#include <errno.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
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
static volatile int seen;
static void nudge(int s) { seen++; (void)s; }
static void *nudger(void *arg) {
    for (int i = 0; i < 20; i++) usleep(2000), pthread_kill(*(pthread_t *)arg, SIGUSR1);
    usleep(2000);
    sem_post(&work);
    return 0;
}
/* The kernel ends such a wait with EINTR. No handler without the flag was there yet. */
static void restarted(void) {
    pthread_t self = pthread_self(), t;
    struct sigaction a = {.sa_handler = nudge, .sa_flags = SA_RESTART};
    struct timespec end;
    sigaction(SIGUSR1, &a, 0);
    sem_init(&work, 0, 0);
    clock_gettime(CLOCK_REALTIME, &end);
    end.tv_sec += 20;
    pthread_create(&t, 0, nudger, &self);
    int r = sem_timedwait(&work, &end), e = r ? errno : 0;
    pthread_join(t, 0);
    printf("restarted %d %d seen %d\n", r, e, seen > 0);
}
static void *answers(void *arg) {
    for (;;) if (sem_wait(&work) || sem_post(&room)) ADD(odd, 1);
    return arg;
}
static int unflagged(void) {
    struct { unsigned short code; unsigned char yes, no; unsigned k; } code[] = {
        {0x20, 0, 0, 0}, {0x15, 0, 3, SYS_futex}, /* the number of the call */
        {0x20, 0, 0, 24}, {0x45, 0, 1, 128},      /* its second argument */
        {0x06, 0, 0, 0x50000 | ENOSYS}, {0x06, 0, 0, 0x7fff0000},
    };
    struct { unsigned short n; void *code; } filter = {6, code};
    pthread_t t;
    alarm(20);
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, 2, &filter)) return 1;
    static int word;
    if (syscall(SYS_futex, &word, 129, 1) != -1 || errno != ENOSYS) return 2;
    sem_init(&work, 0, 0);
    sem_init(&room, 0, 0);
    pthread_create(&t, 0, answers, 0);
    for (int i = 0; i < 200; i++) {
        if (i % 2) usleep(500); /* the other thread sleeps by then */
        if (sem_post(&work) || sem_wait(&room)) return 3;
    }
    return odd ? 4 : 0;
}
int main(void) {
    int status = -1;
    alarm(100);
    restarted();
    fflush(stdout);
    pid_t child = fork();
    if (!child) _exit(unflagged());
    waitpid(child, &status, 0);
    printf("without the flag %d\n", status);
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

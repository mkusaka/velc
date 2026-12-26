/* What the proofs assume about the kernel, asked of the kernel itself. The
   program does not depend on the C library: both runs check the same calls. */
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

enum { WAIT = 0, WAKE = 1, PRIVATE = 128, THREADS = 6, ROUNDS = 30000 };
static uint32_t word;
static long woken, zero, odd, over;
#define ADD(x, n) __atomic_add_fetch(&(x), n, __ATOMIC_SEQ_CST)
static long futex(uint32_t *a, int op, uint32_t v, const struct timespec *t) { return syscall(SYS_futex, a, op, v, t, 0, 0); }
static void nothing(int s) { (void)s; }

/* A call that ends with an error did not take a wakeup: the kernel never tells
   of more wakeups than there are calls that return 0. */
static void *sleeper(void *arg) {
    for (long i = 0; i < ROUNDS; i++) {
        struct timespec t = {0, 1 + (i * 37 + (long)arg) % 40000};
        if (!futex(&word, WAIT | PRIVATE, 0, &t)) ADD(zero, 1);
        else if (errno != ETIMEDOUT && errno != EINTR) ADD(odd, 1);
    }
    ADD(over, 1);
    return 0;
}
static int same;
static void *hold(void *arg) { return (void *)futex(&word, *(int *)arg, 0, 0); }
static void settle(void) { nanosleep(&(struct timespec){0, 50000000}, 0); }

int main(void) {
    struct sigaction sa = {.sa_handler = nothing};
    sigaction(SIGUSR1, &sa, 0);
    alarm(100);
    /* The kernel compares first. Another value does not sleep. */
    long r = futex(&word, WAIT | PRIVATE, 1, 0);
    printf("other value: %ld %d\n", r, errno == EAGAIN);
    printf("private futexes: %d\n", futex(&word, WAKE | PRIVATE, 1, 0) == 0);

    pthread_t t[THREADS];
    for (long i = 0; i < THREADS; i++) pthread_create(t + i, 0, sleeper, (void *)i);
    for (int i = 0; ADD(over, 0) < THREADS; i++) {
        woken += futex(&word, WAKE | PRIVATE, i % 5 ? 1 : INT_MAX, 0);
        if (i % 16 == 0) pthread_kill(t[i / 16 % THREADS], SIGUSR1);
    }
    for (int i = 0; i < THREADS; i++) pthread_join(t[i], 0);
    printf("wakeups lost: %d, odd %ld, some %d\n", woken > zero, odd, woken > 0);

    /* One wakes one, INT_MAX wakes all. */
    static int op = WAIT | PRIVATE, shared = WAIT;
    for (int i = 0; i < THREADS; i++) pthread_create(t + i, 0, hold, &op);
    settle();
    printf("one: %ld\n", futex(&word, WAKE | PRIVATE, 1, 0));
    printf("all: %ld\n", futex(&word, WAKE | PRIVATE, INT_MAX, 0));
    for (int i = 0; i < THREADS; i++) pthread_join(t[i], 0);

    /* A private wakeup does not reach a shared sleeper. */
    pthread_create(t, 0, hold, &shared);
    settle();
    same = futex(&word, WAKE | PRIVATE, INT_MAX, 0);
    printf("private to shared: %d\n", same);
    printf("shared to shared: %ld\n", futex(&word, WAKE, INT_MAX, 0));
    pthread_join(t[0], 0);
}

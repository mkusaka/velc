/* One post for two sleeping threads, one of which is cancelled, interrupted or
   out of time at the same moment. The token must reach exactly one of them, or
   stay: a thread that gives up must not take the wakeup of the other with it.
   A lost wakeup hangs. */
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <time.h>
#include <unistd.h>

enum { ROUNDS = 400, CANCEL = 0, SIGNAL, DEADLINE, KINDS };
static const char *const names[] = {"cancel", "signal", "deadline"};
static sem_t sem;
static int kind, up, ended;
static unsigned spin;

static void nothing(int s) { (void)s; }
static void *victim(void *arg) {
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    t.tv_nsec += 30000 + spin % 64 * 500;
    if (t.tv_nsec >= 1000000000) t.tv_nsec -= 1000000000, t.tv_sec++;
    __atomic_add_fetch(&up, 1, __ATOMIC_SEQ_CST);
    int r = kind == DEADLINE ? sem_timedwait(&sem, &t) : sem_wait(&sem);
    int e = errno;
    __atomic_store_n(&ended, 1, __ATOMIC_SEQ_CST);
    return !r ? (void *)1 : e == EINTR || e == ETIMEDOUT ? (void *)2 : arg;
}
static void *other(void *arg) {
    __atomic_add_fetch(&up, 1, __ATOMIC_SEQ_CST);
    while (sem_wait(&sem)) if (errno != EINTR) return arg;
    return (void *)1;
}
static void pass(unsigned n) { for (volatile unsigned i = 0; i < n; i++); }

int main(void) {
    struct sigaction sa = {.sa_handler = nothing};
    sigaction(SIGUSR1, &sa, 0);
    alarm(150);
    for (kind = 0; kind < KINDS; kind++) {
        long odd = 0, gave_up = 0;
        for (int i = 0; i < ROUNDS; i++) {
            pthread_t a, b;
            void *ra, *rb;
            up = ended = 0, spin = i * 7;
            sem_init(&sem, 0, 0);
            pthread_create(&a, 0, victim, 0);
            pthread_create(&b, 0, other, 0);
            while (__atomic_load_n(&up, __ATOMIC_SEQ_CST) < 2) sched_yield();
            pass(i % 3 * 4000);
            if (i & 1 && kind != DEADLINE) kind == CANCEL ? pthread_cancel(a) : pthread_kill(a, SIGUSR1);
            pass(spin % 256);
            /* Some deadlines pass for certain. */
            while (kind == DEADLINE && i % 8 == 0 && !__atomic_load_n(&ended, __ATOMIC_SEQ_CST)) sched_yield();
            sem_post(&sem);
            pass(spin % 128);
            if (!(i & 1) && kind != DEADLINE) kind == CANCEL ? pthread_cancel(a) : pthread_kill(a, SIGUSR1);
            /* A signal that came before the wait does not end it. */
            while (kind == SIGNAL && !__atomic_load_n(&ended, __ATOMIC_SEQ_CST)) {
                pthread_kill(a, SIGUSR1);
                sched_yield();
            }
            /* Only if the victim got the token does the other one need its own. */
            pthread_join(a, &ra);
            if (ra == (void *)1) sem_post(&sem);
            else if (ra == PTHREAD_CANCELED || ra == (void *)2) gave_up++;
            else odd++;
            pthread_join(b, &rb);
            int v;
            sem_getvalue(&sem, &v);
            /* The second word counts the waiters. All of them are gone. */
            if (rb != (void *)1 || v || ((volatile int *)&sem)[1]) odd++;
        }
        printf("%s: odd %ld, somebody gave up %d\n", names[kind], odd, gave_up > 0);
    }
}

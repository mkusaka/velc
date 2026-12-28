#define _GNU_SOURCE
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <sys/select.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#define CHECK(e) do { if (!(e)) { fprintf(stderr, "failed: %s\n", #e); return 1; } } while (0)

static volatile sig_atomic_t tick;
static void wake(int sig) { tick = sig; }

static long long now(void)
{
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) return -1;
    return t.tv_sec * 1000000000LL + t.tv_nsec;
}

int main(void)
{
    int p[2];
    CHECK(pipe(p) == 0);
    CHECK(dup2(p[0], p[0]) == p[0]);
    CHECK(close(p[0]) == 0);
    CHECK(dup2(p[0], p[0]) == -1 && errno == EBADF);
    CHECK(close(p[1]) == 0);

    struct sigaction sa = {.sa_handler = wake};
    CHECK(sigemptyset(&sa.sa_mask) == 0);
    CHECK(sigaction(SIGALRM, &sa, NULL) == 0);
    /* Bound waits even if a finite timeout is mistaken for infinity. */
    CHECK(alarm(3) == 0);
    CHECK(poll(NULL, 0, 0) == 0);
    long long start = now();
    CHECK(start >= 0 && poll(NULL, 0, 1023) == 0);
    CHECK(now() - start >= 1023000000LL);
    struct timeval tv = {0, 23456};
    start = now();
    CHECK(start >= 0 && select(0, NULL, NULL, NULL, &tv) == 0);
    CHECK(now() - start >= 23456000);
    CHECK(!tick);

    /* Repeat so that a signal just before entry cannot strand the test. */
    struct itimerval timer = {{0, 20000}, {0, 20000}};
    CHECK(setitimer(ITIMER_REAL, &timer, NULL) == 0);
    CHECK(poll(NULL, 0, -1) == -1 && errno == EINTR && tick == SIGALRM);
    tick = 0;
    CHECK(select(0, NULL, NULL, NULL, NULL) == -1 && errno == EINTR && tick == SIGALRM);
    tick = 0;
    CHECK(pause() == -1 && errno == EINTR && tick == SIGALRM);
    CHECK(setitimer(ITIMER_REAL, &(struct itimerval){0}, NULL) == 0);
    puts("dup2, poll, select and pause passed");
    return 0;
}

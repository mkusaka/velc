#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

extern pid_t _Fork(void);

static struct trace {
    unsigned n;
    char event[16];
} logbuf;
static atomic_int stage;
static int late;

#define CHECK(test) do { if (!(test)) { puts("failed: " #test); return 1; } } while (0)

static void record(char c)
{
    if (logbuf.n == sizeof logbuf.event) _exit(2);
    logbuf.event[logbuf.n++] = c;
}

static void await(int next)
{
    while (atomic_load(&stage) < next) sched_yield();
}

#define HANDLER(name, id) static void name(void) { record(id); }
HANDLER(pre1, '1') HANDLER(pre3, '3')
HANDLER(parent1, 'A') HANDLER(parent2, 'B') HANDLER(parent3, 'C')
HANDLER(child1, 'a') HANDLER(child2, 'b') HANDLER(child3, 'c')

static void pre2(void)
{
    record('2');
    if (late) {
        atomic_store(&stage, 1);
        await(2);
    }
}

static void *register_third(void *arg)
{
    (void)arg;
    await(1);
    if (pthread_atfork(pre3, parent3, child3)) _exit(3);
    atomic_store(&stage, 2);
    await(3);
    return NULL;
}

int main(int argc, char **argv)
{
    CHECK(argc == 2);
    late = !strcmp(argv[1], "late");
    int wrong = !strcmp(argv[1], "bypass");
    CHECK(late || wrong || !strcmp(argv[1], "common"));
    CHECK(!pthread_atfork(pre1, parent1, child1));
    CHECK(!pthread_atfork(pre2, parent2, child2));
    pthread_t peer;
    CHECK(!pthread_create(&peer, NULL, register_third, NULL));
    if (!late) {
        atomic_store(&stage, 1);
        await(2);
    }
    int pipefd[2];
    CHECK(!pipe(pipefd));
    pid_t pid = wrong ? _Fork() : fork();
    CHECK(pid >= 0);
    if (!pid) {
        close(pipefd[0]);
        _exit(write(pipefd[1], &logbuf, sizeof logbuf) == sizeof logbuf ? 0 : 4);
    }
    close(pipefd[1]);
    struct trace other;
    CHECK(read(pipefd[0], &other, sizeof other) == sizeof other);
    close(pipefd[0]);
    int status;
    CHECK(waitpid(pid, &status, 0) == pid && status == 0);
    atomic_store(&stage, 3);
    CHECK(!pthread_join(peer, NULL));
    CHECK(other.n <= sizeof other.event);
    printf("parent %.*s\nchild %.*s\n", (int)logbuf.n, logbuf.event, (int)other.n, other.event);
    return 0;
}

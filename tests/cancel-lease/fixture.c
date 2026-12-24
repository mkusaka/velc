#define _GNU_SOURCE 1
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <sched.h>
#include <unistd.h>
#include <sys/wait.h>
#include <stdio.h>
#include <errno.h>

extern uint64_t __velc_cancel_lease_self(void);
extern int __velc_cancel_request_ticket(uint64_t);
extern void __velc_cancel_checkpoint(void);
#define CHECK(p) do { if (!(p)) { fprintf(stderr, "line %d\n", __LINE__); _Exit(90); } } while (0)
struct job { atomic_uint_fast64_t ticket; atomic_int ready, go, cleanup; };
static void cleanup(void *argument)
{
    struct job *j = argument;
    uint64_t t = atomic_load(&j->ticket);
    CHECK(__velc_cancel_lease_self() == 0);
    CHECK(t && __velc_cancel_request_ticket(t) == -ESRCH);
    atomic_store(&j->cleanup, 1);
}
static void *worker(void *argument)
{
    struct job *j = argument;
    uint64_t ticket = __velc_cancel_lease_self();
    CHECK(ticket == __velc_cancel_lease_self());
    atomic_store(&j->ticket, ticket);
    atomic_store(&j->ready, 1);
    while (!atomic_load(&j->go)) sched_yield();
    if (ticket) {
        pthread_cleanup_push(cleanup, j);
        __velc_cancel_checkpoint();
        pthread_cleanup_pop(0);
        atomic_store(&j->cleanup, 1);
    }
    return j;
}
static void *poster(void *argument)
{
    struct job *j = argument;
    const uint64_t t = atomic_load(&j->ticket);
    CHECK(__velc_cancel_request_ticket(t) == 1);
    CHECK(__velc_cancel_request_ticket(t) == 0);
    atomic_store(&j->go, 1);
    return j;
}
static void wait_ready(struct job *j)
{
    while (!atomic_load(&j->ready)) sched_yield();
}
int main(void)
{
    CHECK(__velc_cancel_lease_self() == 0);
    CHECK(__velc_cancel_request_ticket(0) == -ESRCH);
    CHECK(__velc_cancel_request_ticket(UINT64_MAX) == -ESRCH);
    pthread_t thread, helper;
    struct job j = {0};
    void *out = 0;
    CHECK(!pthread_create(&thread, 0, worker, &j));
    wait_ready(&j);
    const uint64_t old = atomic_load(&j.ticket);
    CHECK(old);
    pid_t child = _Fork();
    CHECK(child >= 0);
    if (!child) {
        CHECK(__velc_cancel_request_ticket(old) == -ESRCH);
        CHECK(__velc_cancel_lease_self() == 0);
        _Exit(0);
    }
    int status;
    CHECK(waitpid(child, &status, 0) == child && WIFEXITED(status) && WEXITSTATUS(status) == 0);
    CHECK(!pthread_create(&helper, 0, poster, &j));
    CHECK(!pthread_join(thread, &out) && out == PTHREAD_CANCELED);
    CHECK(!pthread_join(helper, &out) && out == &j);
    CHECK(atomic_load(&j.cleanup) == 1 && __velc_cancel_request_ticket(old) == -ESRCH);

    struct job next = {0};
    CHECK(!pthread_create(&thread, 0, worker, &next));
    wait_ready(&next);
    uint64_t current = atomic_load(&next.ticket);
    CHECK(current > old && __velc_cancel_request_ticket(old) == -ESRCH);
    CHECK(!pthread_detach(thread));
    CHECK(__velc_cancel_request_ticket(current) == -ESRCH);
    atomic_store(&next.go, 1);
    while (!atomic_load(&next.cleanup)) sched_yield();
    puts("cancel lease: pending-only; cleanup retirement; join/reap; detached and fork-child refusal");
    return 0;
}

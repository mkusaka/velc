#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define CHECK(e) do { if (!(e)) { fputs("failed: " #e "\n", stderr); _exit(1); } } while (0)

_Alignas(16384) static unsigned char stack[256 * 1024];
static _Thread_local unsigned tls = 19;
static atomic_int stage;
static unsigned cleaned;
static int reached; /* the generation that came to its checkpoint; read after it, or by its own cleanup */
static char result;

static void await(int n)
{
    while (atomic_load(&stage) < n) sched_yield();
}

static void cleanup(void *arg)
{
    CHECK(reached == *(int *)arg); /* not canceled before the checkpoint */
    cleaned++;
}

static void *work(void *arg)
{
    int generation = *(int *)arg, type = -1;
    uintptr_t local = (uintptr_t)&generation, base = (uintptr_t)stack;
    CHECK(base <= local && local < base + sizeof stack);
    CHECK(tls == 19 && !dlerror());
    tls = 29;
    printf("fresh %d\n", generation);
    CHECK(!dlopen("velc-protocol-does-not-exist.so", RTLD_NOW) && dlerror() && !dlerror());
    printf("diagnostic %d\n", generation);
    CHECK(!pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, &type) && type == PTHREAD_CANCEL_DEFERRED);
    pthread_cleanup_push(cleanup, &generation);
    atomic_store(&stage, 1);
    await(2);
    reached = generation;
    pthread_testcancel();
    pthread_cleanup_pop(1);
    return &result;
}

int main(int argc, char **argv)
{
    CHECK(argc == 2);
    int no_delivery = !strcmp(argv[1], "no-delivery");
    CHECK(no_delivery || !strcmp(argv[1], "reuse"));
    pthread_attr_t attr;
    CHECK(!pthread_attr_init(&attr));
    CHECK(!pthread_attr_setstack(&attr, stack, sizeof stack));
    for (int n = 1; n <= 2; n++) {
        void *value = NULL;
        pthread_t thread;
        atomic_store(&stage, 0);
        CHECK(!pthread_create(&thread, &attr, work, &n));
        await(1);
        if (n == 1) {
            puts("cancel 1");
            if (!no_delivery) CHECK(!pthread_cancel(thread));
        }
        atomic_store(&stage, 2);
        CHECK(!pthread_join(thread, &value));
        CHECK(cleaned == (unsigned)n && (value == PTHREAD_CANCELED || value == &result));
        printf("joined %d %s\n", n, value == PTHREAD_CANCELED ? "canceled" : "returned");
    }
    CHECK(!pthread_attr_destroy(&attr));
    return 0;
}

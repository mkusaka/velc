#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#define CHECK(e) do { if (!(e)) { fputs("failed: " #e "\n", stderr); _exit(1); } } while (0)

static pthread_cond_t *condition;
static pthread_mutex_t mutex;
static atomic_int ready;
static int go;

static void *waiter(void *arg)
{
    (void)arg;
    CHECK(!pthread_mutex_lock(&mutex));
    atomic_fetch_add(&ready, 1);
    while (!go) CHECK(!pthread_cond_wait(condition, &mutex));
    puts("ok");
    CHECK(!pthread_mutex_unlock(&mutex)); /* EPERM if the wait came back without the mutex */
    return NULL;
}

static void destroy(size_t len)
{
    CHECK(!pthread_cond_destroy(condition));
    CHECK(!mprotect(condition, len, PROT_NONE));
    puts("destroy");
}

int main(int argc, char **argv)
{
    CHECK(argc == 3);
    int shared = !strcmp(argv[1], "shared"), late = !strcmp(argv[2], "late");
    CHECK(shared || !strcmp(argv[1], "private"));
    CHECK(late || !strcmp(argv[2], "early"));
    long page = sysconf(_SC_PAGESIZE);
    CHECK(page > 0);
    size_t len = (size_t)page;
    condition = mmap(NULL, len, PROT_READ | PROT_WRITE, MAP_ANONYMOUS | MAP_SHARED, -1, 0);
    CHECK(condition != MAP_FAILED);
    pthread_mutexattr_t ma;
    pthread_condattr_t ca;
    CHECK(!pthread_mutexattr_init(&ma) && !pthread_condattr_init(&ca));
    CHECK(!pthread_mutexattr_settype(&ma, PTHREAD_MUTEX_ERRORCHECK));
    if (shared) {
        CHECK(!pthread_mutexattr_setpshared(&ma, PTHREAD_PROCESS_SHARED));
        CHECK(!pthread_condattr_setpshared(&ca, PTHREAD_PROCESS_SHARED));
    }
    CHECK(!pthread_mutex_init(&mutex, &ma) && !pthread_cond_init(condition, &ca));
    pthread_t threads[2];
    for (int i = 0; i < 2; i++) CHECK(!pthread_create(&threads[i], NULL, waiter, NULL));
    while (atomic_load(&ready) != 2) sched_yield();
    CHECK(!pthread_mutex_lock(&mutex));
    go = 1;
    CHECK(!pthread_cond_broadcast(condition));
    puts("broadcast");
    if (!late) destroy(len);
    puts("release");
    CHECK(!pthread_mutex_unlock(&mutex));
    for (int i = 0; i < 2; i++) CHECK(!pthread_join(threads[i], NULL));
    if (late) destroy(len);
    CHECK(!munmap(condition, len));
    CHECK(!pthread_mutex_destroy(&mutex));
    return 0;
}

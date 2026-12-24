#include <pthread.h>
#include <threads.h>
#include <errno.h>
#include <stddef.h>
#include <stdint.h>
#include <unistd.h>
#include <limits.h>

extern int run_worker(void *(*func)(void *), void *context);
extern void switch_fixture(int);
#define CHECK(x) do { if (!(x)) return __LINE__; } while (0)
static pthread_key_t key, stale_key, round_key;
static unsigned first_seen, second_seen, error_seen, rounds;
static int payload, stale_payload, anchor;

static void dtor(void *p) {
    first_seen++;
    if (p != &payload || pthread_getspecific(key)) error_seen++;
    if (first_seen < 4 && pthread_setspecific(key, p)) error_seen++;
}
static void other_dtor(void *p) {
    if (p != &anchor || pthread_getspecific(round_key)) error_seen++;
    rounds++;
    if (pthread_setspecific(round_key, p)) error_seen++;
}
static void never_dtor(void *p) {
    (void)p;
    second_seen++;
}
static void *worker(void *p) {
    if (pthread_getspecific(key) || pthread_getspecific(stale_key)) error_seen++;
    if (pthread_setspecific(key, p) || pthread_setspecific(stale_key, &stale_payload)
        || pthread_setspecific(round_key, &anchor)) error_seen++;
    if (pthread_getspecific(key) != p) error_seen++;
    pthread_key_t reused = stale_key;
    if (pthread_key_delete(stale_key)) error_seen++;
    if (pthread_key_create(&stale_key, never_dtor) || stale_key != reused || pthread_getspecific(stale_key)) error_seen++;
    return 0;
}
int main(void) {
    pthread_key_t keys[128], op;
    tss_t t;
    errno = EDOM;
    CHECK(pthread_key_create(&key, dtor) == 0 && errno == EDOM);
    CHECK(pthread_key_create(&stale_key, never_dtor) == 0);
    CHECK(pthread_key_create(&round_key, other_dtor) == 0);
    CHECK(pthread_setspecific(key, &anchor) == 0);
    CHECK(pthread_setspecific(stale_key, &anchor) == 0);
    for (unsigned i = 0; i < 125; ++i) CHECK(!pthread_key_create(&keys[i], NULL));
    CHECK(run_worker(worker, &payload) == 0);
    CHECK(first_seen == 4 && rounds == 4 && second_seen == 0 && error_seen == 0);
    CHECK(pthread_getspecific(key) == &anchor && !pthread_getspecific(stale_key));
    CHECK(!pthread_key_delete(key) && !pthread_key_delete(stale_key) && !pthread_key_delete(round_key));
    for (unsigned i = 0; i < 125; ++i) CHECK(!pthread_key_delete(keys[i]));
    CHECK(tss_create(&t, NULL) == thrd_success);
    CHECK(tss_set(t, &anchor) == thrd_success && tss_get(t) == &anchor);
    CHECK(tss_set(t, NULL) == thrd_success && tss_get(t) == NULL);
    tss_delete(t);
    for (unsigned i = 0; i < 128; ++i) {
        CHECK(!pthread_key_create(&keys[i], NULL));
        for (unsigned j = 0; j < i; ++j) CHECK(keys[i] != keys[j]);
    }
    op = UINT_MAX;
    CHECK(pthread_key_create(&op, NULL) == EAGAIN && op == UINT_MAX);
    CHECK(tss_create(&t, NULL) == thrd_error);
    for (unsigned i = 0; i < 128; ++i) CHECK(!pthread_key_delete(keys[i]));
    CHECK(write(1, "TSD: 128 unique keys, exhaustion, isolation, reuse, 4 bounded destructor rounds\n", 78) == 78);
    return 48;
}

/* Check the pinned interpreter, not velc. Compile one pair of controls at a time. */
#include <assert.h>
#include <pthread.h>
#include <stdatomic.h>

static atomic_int flag;

#if defined(CAS_MATCH)
int main(void)
{
    int expected = 0;
#ifdef WEAKEN
    int ok = atomic_compare_exchange_weak_explicit(&flag, &expected, 1,
                                                 memory_order_relaxed, memory_order_relaxed);
#else
    int ok = atomic_compare_exchange_strong_explicit(&flag, &expected, 1,
                                                   memory_order_relaxed, memory_order_relaxed);
#endif
    assert(ok && "matching CAS must succeed");
}
#elif defined(CAS_FAILURE)
static atomic_int data;
static void *publish(void *ignored)
{
    atomic_store_explicit(&data, 1, memory_order_relaxed);
    atomic_store_explicit(&flag, 1, memory_order_release);
    return 0;
}

int main(void)
{
    pthread_t other;
    pthread_create(&other, 0, publish, 0);
    int expected = 0;
#ifdef WEAKEN
    const memory_order fail_order = memory_order_relaxed;
#else
    const memory_order fail_order = memory_order_acquire;
#endif
    if (!atomic_compare_exchange_strong_explicit(&flag, &expected, 2,
                                                  memory_order_acq_rel, fail_order) && expected == 1)
        assert(atomic_load_explicit(&data, memory_order_relaxed) == 1 && "publication through failed CAS");
    pthread_join(other, 0);
}
#else
static atomic_int other_flag;
static int seen[2];
#ifdef WEAKEN
#define STORE memory_order_release
#define LOAD memory_order_acquire
#else
#define STORE memory_order_seq_cst
#define LOAD memory_order_seq_cst
#endif
static void *first(void *ignored)
{
    atomic_store_explicit(&flag, 1, STORE);
    seen[0] = atomic_load_explicit(&other_flag, LOAD);
    return 0;
}
int main(void)
{
    pthread_t other;
    pthread_create(&other, 0, first, 0);
    atomic_store_explicit(&other_flag, 1, STORE);
    seen[1] = atomic_load_explicit(&flag, LOAD);
    pthread_join(other, 0);
    assert((seen[0] || seen[1]) && "SC store buffering");
}
#endif

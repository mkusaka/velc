#define _POSIX_C_SOURCE 200809L
#include <stdatomic.h>
#include <stdint.h>
#include <pthread.h>
#include <stdio.h>

_Static_assert(ATOMIC_CHAR_LOCK_FREE==2 && ATOMIC_SHORT_LOCK_FREE==2 &&
               ATOMIC_INT_LOCK_FREE==2 && ATOMIC_LONG_LOCK_FREE==2 &&
               ATOMIC_LLONG_LOCK_FREE==2 && ATOMIC_POINTER_LOCK_FREE==2,
               "Linux x86_64 lock-free scalar C atomics");
_Static_assert(sizeof(atomic_int)==4 && sizeof(atomic_uintptr_t)==8 &&
               sizeof(atomic_flag)==1, "native atomic widths");

struct pair { uint64_t lo, hi; };
static _Atomic(struct pair) unsupported;
static atomic_uint_fast64_t count;
static atomic_int ready, observed, maximum;
static atomic_flag gate=ATOMIC_FLAG_INIT;
static unsigned int guarded;
static int payload;
enum { THREADS=4, STEPS=15000 };

static void *worker(void *token) {
    int id=*(int *)token;
    while(!atomic_load_explicit(&ready,memory_order_acquire)) {}
    if(payload==9427) atomic_fetch_add_explicit(&observed,1,memory_order_relaxed);
    for(int i=0;i<STEPS;i++) {
        atomic_fetch_add_explicit(&count,1,memory_order_relaxed);
        while(atomic_flag_test_and_set_explicit(&gate,memory_order_acquire)) {}
        guarded++;
        atomic_flag_clear_explicit(&gate,memory_order_release);
    }
    int current=atomic_load_explicit(&maximum,memory_order_relaxed);
    while(current<id && !atomic_compare_exchange_weak_explicit(&maximum,&current,id,
                       memory_order_acq_rel,memory_order_relaxed)) {}
    return NULL;
}

int main(void) {
    atomic_bool check=0;
    atomic_uchar eight=0;
    atomic_ushort sixteen=0;
    atomic_uint thirtytwo=0;
    atomic_ulong sixtyfour=0;
    int target=41;
    _Atomic(int *) pointer=&target;
    atomic_uint *windows[]={&thirtytwo};
    unsigned index=0;
    if(!atomic_is_lock_free(&check)||!atomic_is_lock_free(&eight)||!atomic_is_lock_free(&sixteen)||
       !atomic_is_lock_free(windows[index++])||index!=1||!atomic_is_lock_free(&sixtyfour)||
       !atomic_is_lock_free(&pointer)||atomic_is_lock_free(&unsupported))return 1;
    atomic_init(&count,0);
    pthread_t handles[THREADS];
    int ids[THREADS];
    for(int i=0;i<THREADS;i++) {
        ids[i]=i+1;
        if(pthread_create(&handles[i],NULL,worker,ids+i))return 2;
    }
    payload=9427;
    atomic_thread_fence(memory_order_release);
    atomic_store_explicit(&ready,1,memory_order_release);
    for(int i=0;i<THREADS;i++)if(pthread_join(handles[i],NULL))return 3;
    atomic_signal_fence(memory_order_seq_cst);
    int other=47;
    if(atomic_exchange_explicit(&pointer,&other,memory_order_acq_rel)!=&target ||
       atomic_load(&pointer)!=&other)return 4;
    int failed=-1;
    if(atomic_compare_exchange_strong(&maximum,&failed,15)||failed!=THREADS)return 5;
    const unsigned long long observed_total=atomic_load(&count);
    if(observed_total!=THREADS*STEPS || guarded!=THREADS*STEPS ||
       atomic_load(&observed)!=THREADS || atomic_load(&maximum)!=THREADS)return 6;
    printf("native C atomics %llu %u %d %d\n",observed_total,guarded,atomic_load(&observed),failed);
    return 0;
}

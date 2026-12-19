#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
typedef void *(*worker_t)(void *);
#ifdef VELOCITY_TEST_NATIVE
static _Alignas(16) char stack[8][1<<16];
static _Atomic int tid[8];
extern long spawn_native(worker_t,void *,void *,_Atomic int *);
int fixture_spawn(unsigned id,worker_t f,void *p) {
    return spawn_native(f,p,stack[id]+sizeof(stack[id]),&tid[id]) <= 0;
}
int fixture_join(unsigned id) {
    while (atomic_load_explicit(&tid[id],memory_order_acquire)) {
        __asm__ volatile("syscall" : : "a"(24) : "rcx","r11","memory");
    }
    return 0;
}
#else
static pthread_t handles[8];
int fixture_spawn(unsigned id,worker_t f,void *p) { return pthread_create(&handles[id],0,f,p); }
int fixture_join(unsigned id) {return pthread_join(handles[id],0);}
#endif

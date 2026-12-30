#define _POSIX_C_SOURCE 200809L
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <pthread.h>

/* The parent prints an order-sensitive digest for each paired run. */
static uint64_t digest = UINT64_C(0x55abc123456);
static void capture(unsigned x) { digest = (digest ^ x)*UINT64_C(1099511628211); }
static void sequence(uint64_t initial)
{
    for (int i=0;i<8192;i++) {
        initial=UINT64_C(6364136223846793005)*initial+1;
        unsigned n=(unsigned)rand();
        if(n != initial>>33) abort();
        capture(n);
    }
}
static uint32_t temper(uint32_t x)
{
    x ^= x>>11;
    x ^= x<<7 & UINT32_C(0x9d2c5680);
    x ^= x<<15 & UINT32_C(0xefc60000);
    x ^= x>>18;
    return x;
}
static void reentrant(unsigned seed)
{
    unsigned s=seed;
    for(int i=0;i<8192;i++) {
        seed=seed*UINT32_C(1103515245)+UINT32_C(12345);
        unsigned n=(unsigned)rand_r(&s);
        if(s!=seed || n!=temper(seed)/2) abort();
        capture(n);
    }
}
#ifdef CONCURRENT
enum { WORKERS=4, LOOPS=8192 };
static pthread_barrier_t start;
static unsigned draws[WORKERS][LOOPS];
static unsigned serial[WORKERS*LOOPS];
static void *worker(void *arg)
{
    unsigned *out=arg;
    int r=pthread_barrier_wait(&start);
    if(r && r!=PTHREAD_BARRIER_SERIAL_THREAD) abort();
    for(int i=0;i<LOOPS;i++) out[i]=(unsigned)rand();
    return NULL;
}
static int compare(const void *a,const void *b)
{
    unsigned x=*(const unsigned *)a, y=*(const unsigned *)b;
    return (x>y)-(x<y);
}
#endif
int main(void)
{
    static const unsigned seeds[]={0,1,2,UINT_MAX,1u<<31,65537,0xfedcbau};
    sequence(0);
    for(unsigned i=0;i<sizeof seeds/sizeof *seeds;i++) {
        srand(seeds[i]);sequence(seeds[i]-1u);
        reentrant(seeds[i]);
    }
#ifdef CONCURRENT
    pthread_t children[WORKERS];
    if(pthread_barrier_init(&start,NULL,WORKERS)) return 9;
    srand(10);
    for(int i=0;i<WORKERS;i++) if(pthread_create(children+i,NULL,worker,draws[i])) return 3;
    for(int i=0;i<WORKERS;i++) if(pthread_join(children[i],NULL)) return 4;
    if(pthread_barrier_destroy(&start)) return 10;
    /* Expected values from the recurrence, since rand now takes the path of the threads. */
    uint64_t state=9;
    for(int i=0;i<WORKERS*LOOPS;i++) {
        state=UINT64_C(6364136223846793005)*state+1;
        serial[i]=(unsigned)(state>>33);
    }
    state=UINT64_C(6364136223846793005)*state+1;
    if((unsigned)rand()!=state>>33) return 5;
    srand(10);
    if((unsigned)rand()!=serial[0]) return 8;
    qsort(draws, WORKERS*LOOPS, sizeof(unsigned),compare);
    qsort(serial,WORKERS*LOOPS,sizeof(unsigned),compare);
    for(int i=0;i<WORKERS*LOOPS;i++) {
        if(draws[i/LOOPS][i%LOOPS]!=serial[i]) return 6;
        if(serial[i]>RAND_MAX) return 7;
    }
    #endif
    printf("compatible seeded/unseeded, reentrant RNG\n%016llx\n", (unsigned long long)digest);
    return 0;
}

// Measure malloc/free pairs, including handing whole batches to a peer.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#ifdef LINK_ONLY
int main(void) {
    void *p = malloc(100);
    if (!p) return 1;
    free(p);
    return 0;
}
#else
enum { WORKERS = 4, BATCH = 32 };
static pthread_barrier_t gate;
static unsigned char *batch[2][BATCH];
static size_t size, rounds;
static int cross;

static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static void *worker(void *arg) {
    uintptr_t id = (uintptr_t)arg;
    unsigned char *local;
    unsigned char **out = cross ? batch[id] : &local;
    unsigned char **in = cross ? batch[id ^ 1] : &local;
    int count = cross ? BATCH : 1;
    pthread_barrier_wait(&gate);
    for (size_t r = 0; r < rounds; r++) {
        for (int i = 0; i < count; i++) {
            out[i] = malloc(size);
            if (!out[i]) abort();
            out[i][0] = id;
            out[i][size-1] = i;
        }
        if (cross) pthread_barrier_wait(&gate);
        for (int i = 0; i < count; i++) {
            if (in[i][0] != (id ^ cross) || in[i][size-1] != i) abort();
            free(in[i]);
        }
        if (cross) pthread_barrier_wait(&gate);
    }
    return NULL;
}

static uint64_t time_pairs(int threads) {
    pthread_t t[WORKERS];
    if (pthread_barrier_init(&gate, NULL, threads)) abort();
    for (int i = 1; i < threads; i++)
        if (pthread_create(&t[i], NULL, worker, (void *)(uintptr_t)i)) abort();
    uint64_t start = ns();
    worker(NULL);
    for (int i = 1; i < threads; i++) if (pthread_join(t[i], NULL)) abort();
    uint64_t elapsed = ns() - start;
    pthread_barrier_destroy(&gate);
    return elapsed;
}

static long rss(void) {
    char line[256];
    long kb;
    FILE *f = fopen("/proc/self/smaps_rollup", "r");
    if (!f) abort();
    while (fgets(line, sizeof line, f)) {
        if (sscanf(line, "Rss: %ld kB", &kb) == 1) {
            fclose(f);
            return kb;
        }
    }
    abort();
}

int main(void) {
    size_t sizes[] = {16,32,64,128,256,512,1024,2048,4096,4097,8192,16384,32768,65536,131072};
    puts("bytes ns/pair: single four cross; KiB: before live freed");
    for (size_t s = 0; s < sizeof sizes / sizeof *sizes; s++) {
        size = sizes[s];
        printf("%zu", size);
        for (int mode = 0; mode < 3; mode++) {
            cross = mode == 2;
            int threads = cross ? 2 : mode ? WORKERS : 1;
            rounds = (size <= 4096 ? 100000 : 2000) / (cross ? BATCH : 1);
            uint64_t a = time_pairs(threads), b = time_pairs(threads), c = time_pairs(threads);
            uint64_t median = a < b ? (c < a ? a : c < b ? c : b) : (c < b ? b : c < a ? c : a);
            printf(" %.2f", (double)median / (rounds * threads * (cross ? BATCH : 1)));
        }
        unsigned char *p[1024];
        long before = rss();
        for (int i = 0; i < 1024; i++) {
            p[i] = malloc(size);
            if (!p[i]) abort();
            for (size_t j = 0; j < size; j += 4096) p[i][j] = i;
            p[i][size-1] = i;
        }
        long live = rss();
        for (int i = 0; i < 1024; i++) free(p[i]);
        printf(" %ld %ld %ld\n", before, live, rss());
    }
}
#endif

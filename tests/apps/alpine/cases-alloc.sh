# Allocation speed and footprint by size. The "info" lines are measurements.

== alloc-size 300s
cat >a.c <<'EOF'
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static long rss(void) { char l[200]; long v = 0; FILE *f = fopen("/proc/self/status", "r"); while (fgets(l, sizeof l, f)) if (!strncmp(l, "VmRSS:", 6)) v = atol(l + 6); fclose(f); return v; }
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
int main(void) {
    static const size_t sizes[] = {64, 600, 3000, 5000, 12000, 24000, 40000, 100000};
    static char *live[100000];
    for (unsigned s = 0; s < sizeof sizes / sizeof *sizes; s++) {
        size_t n = sizes[s];
        double t = now();
        for (int i = 0; i < 100000; i++) { int k = i % 64; free(live[k]); live[k] = malloc(n); memset(live[k], 1, n); }
        double pair = (now() - t) / 100000;
        for (int k = 0; k < 64; k++) free(live[k]), live[k] = 0;
        /* About 64 MiB of live blocks, then none. */
        int count = (64 << 20) / n < 100000 ? (64 << 20) / n : 100000;
        long before = rss();
        for (int i = 0; i < count; i++) { live[i] = malloc(n); memset(live[i], 1, n); }
        long full = rss() - before;
        for (int i = 0; i < count; i++) free(live[i]), live[i] = 0;
        printf("info size %zu: %.0f ns a turn, %d live take %ld KiB of %zu KiB asked, %ld KiB stay\n", n, pair, count, full, count * n / 1024, rss() - before);
    }
    puts("done");
}
EOF
gcc -O2 -fno-builtin a.c -o a && ./a

== alloc-holes 300s
cat >a.c <<'EOF'
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
static void *same(void *p) { return p; }
/* Many live 600-byte blocks, every other one freed: about 150 MiB at most.
 * Then what else needs a mapping of its own. */
int main(void) {
    enum { N = 200000 };
    static char *p[N];
    long failed = 0, first = -1, maps = 0;
    for (int i = 0; i < N; i++) if ((p[i] = malloc(600))) memset(p[i], 1, 600); else failed++;
    for (int i = 0; i < N; i += 2) free(p[i]), p[i] = 0;
    for (int i = 0; i < N; i += 2) if ((p[i] = malloc(40000))) p[i][0] = 1, free(p[i]), p[i] = 0; else { failed++; if (first < 0) first = i; break; }
    errno = 0;
    char *big = malloc(1 << 20);
    printf("failed %ld, then a megabyte %s\n", failed, big ? "ok" : strerror(errno));
    int threads = 0;
    for (pthread_t t; threads < 8 && !pthread_create(&t, 0, same, 0); threads++) pthread_join(t, 0);
    char *two = mmap(0, 3 << 12, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    printf("threads %d, guarded page %d\n", threads, two != MAP_FAILED && !mprotect(two + 4096, 4096, PROT_READ));
    for (int i = 0; i < N; i++) free(p[i]);
    FILE *f = fopen("/proc/self/maps", "r");
    if (!f) return puts("no maps"), 1;
    for (int c; (c = getc(f)) != EOF;) maps += c == '\n';
    printf("info mappings %ld after freeing all\n", maps);
    fclose(f);
    char l[200];
    if ((f = fopen("/proc/self/status", "r"))) while (fgets(l, sizeof l, f)) if (!strncmp(l, "VmRSS:", 6)) printf("info after freeing all %s", l);
}
EOF
gcc -O2 -fno-builtin a.c -o a && ./a

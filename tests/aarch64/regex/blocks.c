/* What block.rs of velc-regex trusts of malloc, realloc and free: blocks are aligned to
   16 bytes and do not overlap, a larger block keeps the contents, and a failed
   call returns null and keeps the old block. */
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>

enum { BLOCKS = 8, STEPS = 18 };
static long checks, bad;

static void check(int ok, const char *what, size_t size)
{
    checks++;
    if (!ok && bad++ < 20) printf("%s at %zu bytes\n", what, size);
}

static unsigned char value(int block, size_t i) { return (unsigned char)(i * 31 + i / 251 + block * 7 + 1); }

static int holds(const unsigned char *p, int block, size_t size)
{
    for (size_t i = 0; i < size; i++) if (p[i] != value(block, i)) return 0;
    return 1;
}

int main(void)
{
    unsigned char *p[BLOCKS] = {0};
    size_t size[BLOCKS] = {0};
    for (int step = 0; step < STEPS; step++)
        for (int b = 0; b < BLOCKS; b++) {
            size_t more = ((size_t)8 << step) + (size_t)b * 24;
            unsigned char *q = realloc(p[b], more);
            check(q && (uintptr_t)q % 16 == 0, "no aligned block", more);
            if (!q) return 1;
            check(holds(q, b, size[b]), "contents lost", more);
            p[b] = q;
            for (size[b] = 0; size[b] < more; size[b]++) q[size[b]] = value(b, size[b]);
            errno = 0;
            check(!realloc(q, PTRDIFF_MAX) && errno == ENOMEM, "a block of any size", more);
            check(holds(q, b, more), "block lost by a failure", more);
            check(!realloc(0, PTRDIFF_MAX), "a new block of any size", more);
        }
    /* The kernel refuses, not the check of the size. */
    struct rlimit limit;
    getrlimit(RLIMIT_AS, &limit);
    struct rlimit none = {0, limit.rlim_max};
    check(!setrlimit(RLIMIT_AS, &none), "setrlimit", 0);
    for (int b = 0; b < BLOCKS; b++) {
        check(!realloc(p[b], (size_t)64 << 20), "a block without memory", size[b]);
        check(holds(p[b], b, size[b]), "block lost without memory", size[b]);
    }
    setrlimit(RLIMIT_AS, &limit);
    /* The others stay when one is freed and its memory is used again. */
    for (int b = 0; b < BLOCKS; b++) {
        size_t old = size[b];
        free(p[b]);
        unsigned char *q = b % 2 ? malloc(old) : realloc(0, old);
        check(q && (uintptr_t)q % 16 == 0, "no new block", old);
        if (!q) return 1;
        for (size_t i = 0; i < old; i++) q[i] = 0xee;
        for (int c = b + 1; c < BLOCKS; c++) check(holds(p[c], c, size[c]), "overlap", size[c]);
        free(q);
    }
    printf("%ld checks, %ld bad\n", checks, bad);
    return bad != 0;
}

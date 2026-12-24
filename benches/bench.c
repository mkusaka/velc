#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <sched.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>

/* Linux x86_64 measurement harness. No timed libc calls besides the target. */
typedef void *(*copy_fn)(void *, const void *, size_t);
typedef void *(*set_fn)(void *, int, size_t);
typedef int (*cmp_fn)(const void *, const void *, size_t);
static volatile uintptr_t sink;

static void die(const char *message) {
    fprintf(stderr, "bench: %s\n", message);
    exit(2);
}

static int same_inode(const char *a, const char *b) {
    struct stat sa, sb;
    return stat(a, &sa) == 0 && stat(b, &sb) == 0 &&
           sa.st_dev == sb.st_dev && sa.st_ino == sb.st_ino;
}

static void *required_symbol(void *scope, const char *name, const char *owner) {
    Dl_info info = {0};
    dlerror();
    void *sym = dlsym(scope, name);
    const char *err = dlerror();
    if (err || !sym) {
        fprintf(stderr, "bench: dlsym %s: %s\n", name, err ? err : "NULL");
        exit(2);
    }
    if (!dladdr(sym, &info) || !info.dli_fname || !same_inode(info.dli_fname, owner)) {
        fprintf(stderr, "bench: %s resolved from %s, expected %s; refusing benchmark\n",
                name, info.dli_fname ? info.dli_fname : "unknown ELF", owner);
        exit(2);
    }
    fprintf(stderr, "bench: %s owner=%s offset=%#" PRIxPTR "\n",
            name, info.dli_fname, (uintptr_t)sym - (uintptr_t)info.dli_fbase);
    return sym;
}

static uint64_t ticks(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC_RAW, &now) != 0) die("clock_gettime failed");
    return (uint64_t)now.tv_sec * UINT64_C(1000000000) + (uint64_t)now.tv_nsec;
}

enum op { COPY, MOVE, SET, CMP };
enum pattern { NORMAL, RIGHT1, LEFT1, RIGHT32, LEFT32, EQUAL, DIFF_FIRST, DIFF_LAST };
struct test { enum op op; enum pattern pat; size_t n, src_off, dst_off; };

static const char *const names[] = { "memcpy", "memmove", "memset", "memcmp" };
static const char *const patterns[] = {
    "disjoint", "overlap-right-1", "overlap-left-1", "overlap-right-32",
    "overlap-left-32", "equal", "first-different", "last-different"
};

static uint64_t time_case(const struct test *t, void *const functions[4],
                          const size_t calls, const size_t slots,
                          unsigned char *arena, const size_t stride) {
    const size_t n = t->n;
    uintptr_t accum = 0;
    unsigned char *src = arena + t->src_off;
    unsigned char *dst = arena + stride / 2 + t->dst_off;
    if (t->pat == RIGHT1 || t->pat == LEFT1 ||
        t->pat == RIGHT32 || t->pat == LEFT32) {
        dst = arena + t->dst_off;
    }
    /* The slot count is a power of two and address selection is identical
       across backends. Initialize outside timing (including overlap). */
    if (t->op == CMP)
        for (size_t slot = 0; slot < slots; slot++) {
            const size_t off = slot * stride;
            for (size_t i = 0; i < n; i++) {
                unsigned char value = (unsigned char)(i + slot * 29 + (i >> 4));
                src[off + i] = value;
                dst[off + i] = value;
            }
            if (t->pat == DIFF_FIRST && n) dst[off] ^= 0x80;
            if (t->pat == DIFF_LAST && n) dst[off + n - 1] ^= 0x80;
        }

    const size_t mask = slots - 1;
    /* Indirect calls through runtime symbol addresses. Return values flow
       into an observable volatile sink after the timing loop. */
    uint64_t start;
    switch (t->op) {
    case COPY: case MOVE: {
        copy_fn f = (copy_fn)functions[t->op];
        start = ticks();
        for (size_t i = 0; i < calls; i++) {
            const size_t off = (i & mask) * stride;
            accum ^= (uintptr_t)f(dst + off, src + off, n);
        }
        break;
    }
    case SET: {
        set_fn f = (set_fn)functions[SET];
        start = ticks();
        for (size_t i = 0; i < calls; i++) {
            const size_t off = (i & mask) * stride;
            accum ^= (uintptr_t)f(dst + off, (int)(i & 255), n);
        }
        break;
    }
    case CMP: {
        cmp_fn f = (cmp_fn)functions[CMP];
        start = ticks();
        for (size_t i = 0; i < calls; i++) {
            const size_t off = (i & mask) * stride;
            accum += (uintptr_t)f(src + off, dst + off, n);
        }
        break;
    }
    default: die("bad operation");
    }
    const uint64_t end = ticks();
    sink ^= accum ^ dst[0];
    return end - start;
}

static unsigned long positive(const char *str, unsigned long upper) {
    errno = 0;
    char *end;
    unsigned long value = strtoul(str, &end, 10);
    if (errno || end == str || *end || !value || value > upper) die("invalid options");
    return value;
}

int main(int argc, char **argv) {
    if (argc != 7 && argc != 10)
        die("usage: bench OWNER {baseline|candidate} SAMPLES SCALE {hot|rotate} SAMPLE_START [SUITE OP ROTATE_MIB]");
    const char *owner = argv[1];
    const int candidate = strcmp(argv[2], "candidate") == 0;
    if (!candidate && strcmp(argv[2], "baseline") != 0) die("invalid backend mode");
    const size_t samples = positive(argv[3], 100);
    const size_t scale = positive(argv[4], 100);
    const int rotate = strcmp(argv[5], "rotate") == 0;
    if (!rotate && strcmp(argv[5], "hot") != 0) die("invalid cache mode");
    const size_t sample_start = positive(argv[6], 1001) - 1;
    const int large = argc == 10 && strcmp(argv[7], "large") == 0;
    if (argc == 10 && !large && strcmp(argv[7], "core") != 0) die("invalid benchmark suite");
    const char *only = argc == 10 ? argv[8] : "all";
    const size_t rotate_bytes = argc == 10 ? positive(argv[9], 256) * 1024 * 1024 : 8 * 1024 * 1024;
    void *scope = RTLD_DEFAULT;
    if (candidate) {
        scope = dlopen(owner, RTLD_NOW | RTLD_LOCAL);
        if (!scope) die(dlerror());
    }
    void *functions[4];
    for (size_t i = 0; i < 4; i++) functions[i] = required_symbol(scope, names[i], owner);

    /* Fixed timing cases form a stable matrix between baseline and candidate. */
    const size_t core_sizes[] = {
        0, 1, 7, 8, 15, 16, 31, 32, 63, 64, 65, 127, 128, 129, 255,
        256, 257, 512, 1024, 2048, 4096, 16384, 65536, 262144, 1048576
    };
    const size_t large_sizes[] = {131072, 262144, 524288, 1048576, 2097152,
                                  4194304, 8388608, 16777216, 33554432};
    const size_t *sizes = large ? large_sizes : core_sizes;
    const size_t size_count = large ? sizeof large_sizes / sizeof *large_sizes
                                    : sizeof core_sizes / sizeof *core_sizes;
    const size_t aligns[][2] = { {0, 0}, {1, 1}, {1, 31}, {31, 63} };
    struct test cases[1024];
    size_t count = 0;
    for (size_t idx = 0; idx < size_count; idx++) {
        size_t n = sizes[idx];
        for (size_t ai = 0; ai < sizeof aligns / sizeof *aligns; ai++) {
            size_t sa = aligns[ai][0], da = aligns[ai][1];
            cases[count++] = (struct test){COPY, NORMAL, n, sa, da};
            cases[count++] = (struct test){MOVE, NORMAL, n, sa, da};
            cases[count++] = (struct test){SET, NORMAL, n, 0, da};
            cases[count++] = (struct test){CMP, EQUAL, n, sa, da};
            if (n) {
                cases[count++] = (struct test){CMP, DIFF_FIRST, n, sa, da};
                cases[count++] = (struct test){CMP, DIFF_LAST, n, sa, da};
            }
        }
        if (n > 1) {
            cases[count++] = (struct test){MOVE, RIGHT1, n, 0, 1};
            cases[count++] = (struct test){MOVE, LEFT1, n, 1, 0};
        }
        if (n > 32) {
            cases[count++] = (struct test){MOVE, RIGHT32, n, 0, 32};
            cases[count++] = (struct test){MOVE, LEFT32, n, 32, 0};
        }
    }
    if (strcmp(only, "all") != 0) {
        size_t found = 0;
        for (size_t i = 0; i < count; i++)
            if (strcmp(only, names[cases[i].op]) == 0) cases[found++] = cases[i];
        if (!found) die("invalid selected operation");
        count = found;
    }
    puts("op,pattern,size,src_off,dst_off,slots,stride,sample,calls,elapsed_ns,cpu");
    size_t order[1024];
    uint64_t random_state = UINT64_C(0x6b195e8f81223409) ^ ((uint64_t)sample_start << 32);
    /* A deterministic per-repetition permutation reduces order/thermal bias
       and is exactly reproducible between libc processes. */
    for (size_t sample = 0; sample < samples; sample++) {
        for (size_t i = 0; i < count; i++) order[i] = i;
        for (size_t i = count - 1; i > 0; i--) {
            random_state = random_state * UINT64_C(6364136223846793005) + 1;
            const size_t j = (random_state >> 32) % (i + 1);
            const size_t tmp = order[i]; order[i] = order[j]; order[j] = tmp;
        }
        for (size_t ci = 0; ci < count; ci++) {
            const struct test *t = &cases[order[ci]];
            const size_t stride = ((t->n + 127) & ~(size_t)63) * 2;
            size_t slots = 1;
            if (rotate)
                while (slots < 4096 && slots * stride * 2 <= rotate_bytes) slots *= 2;
            unsigned char *arena = NULL;
            if (posix_memalign((void **)&arena, 64, slots * stride) != 0) die("allocation failed");
            /* Populate every slot before timed loads or stores. */
            for (size_t i = 0; i < slots * stride; i++) arena[i] = (unsigned char)(i * 13);
            size_t calls = 8388608 / (t->n ? t->n : 1);
            if (calls > 262144) calls = 262144;
            if (calls < 64 && t->n <= 1048576) calls = 64;
            if (calls < 4) calls = 4;
            calls *= scale;
            if (t->pat == DIFF_FIRST) calls = 262144 * scale;
            const size_t warm_calls = calls < 128 ? calls : 128;
            (void)time_case(t, functions, warm_calls, slots, arena, stride);
            const int before = sched_getcpu();
            const uint64_t elapsed_ns = time_case(t, functions, calls, slots, arena, stride);
            const int after = sched_getcpu();
            if (before < 0 || before != after) die("CPU migration or CPU unavailable");
            printf("%s,%s,%zu,%zu,%zu,%zu,%zu,%zu,%zu,%" PRIu64 ",%d\n",
                   names[t->op], patterns[t->pat], t->n, t->src_off, t->dst_off,
                   slots, stride, sample_start + sample, calls, elapsed_ns, after);
            free(arena);
        }
        fflush(stdout);
    }
    return ferror(stdout) ? 2 : 0;
}

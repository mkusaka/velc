#define _XOPEN_SOURCE 700
#define _GNU_SOURCE 1
#include <errno.h>
#include <fenv.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>

static const uint64_t mask = ((uint64_t)1 << 48) - 1;
static uint64_t gx, a = 0x5deece66d, c = 11;
static unsigned count;
static long mode;

static void validate(int ok) {
    if (!ok) {
        fprintf(stderr, "lcg48 row %u mode %ld failed\n", count, mode);
        exit(4);
    }
}
static void record(uint64_t v) {
    validate(errno == 37 && !fetestexcept(FE_ALL_EXCEPT));
    validate(printf("%016llx\n", (unsigned long long)v) == 17);
    errno = 37;
    ++count;
}
static uint64_t word(const unsigned short *p) {
    return (uint64_t)p[0] + ((uint64_t)p[1] << 16) + ((uint64_t)p[2] << 32);
}
static uint64_t next(uint64_t *x) {
    /* Independent exact wide multiply with explicit remainder, not Rust helpers. */
    *x = (__uint128_t)*x * a + c;
    *x &= mask;
    return *x;
}
static uint64_t bits(double d) {
    union { double d; uint64_t u; } r = { .d = d }; return r.u;
}
static uint64_t exact(uint64_t x) {
    if (!x) return mode == FE_DOWNWARD ? UINT64_C(1) << 63 : 0;
    const int k = 63 - __builtin_clzll(x);
    return ((uint64_t)(1023 - 48 + k) << 52) | ((x << (52 - k)) & ((UINT64_C(1) << 52) - 1));
}
static void chain(unsigned short *p) {
    uint64_t e = word(p), n;
    for (unsigned i = 0; i < 128; ++i) {
        n = next(&gx); uint64_t d = bits(drand48()); validate(d == exact(n)); record(d);
        n = next(&e); d = bits(erand48(p)); validate(d == exact(n) && word(p) == n); record(d);
        n = next(&gx); long l = lrand48(); validate(l == (long)(n >> 17)); record(l);
        n = next(&e); l = nrand48(p); validate(l == (long)(n >> 17) && word(p) == n); record(l);
        n = next(&gx); l = mrand48(); validate(l == (int32_t)(n >> 16)); record(l);
        n = next(&e); l = jrand48(p); validate(l == (int32_t)(n >> 16) && word(p) == n); record(l);
    }
}
int main(void) {
    const int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    const long seeds[] = {0, 1, -1, LONG_MIN, LONG_MAX, 0x100000002L, -0x100000002L};
    const long pages = sysconf(_SC_PAGESIZE);
    validate(pages >= 4096);
    char *mem = mmap(NULL,(size_t)pages*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    validate(mem != MAP_FAILED && !mprotect(mem+pages,(size_t)pages,PROT_READ|PROT_WRITE));
    unsigned short *p = (void *)(mem + pages*2 - sizeof(unsigned short)*3);
    unsigned short *q = (void *)(mem + pages);
    unsigned short *config = q;
    *p = 7; p[1] = 11; p[2] = 13;
    errno = 37;
    chain(p); /* cold, zero state and default coefficients */
    for (unsigned m = 0; m < sizeof modes / sizeof *modes; ++m) {
        mode = modes[m]; validate(!fesetround(mode) && !feclearexcept(FE_ALL_EXCEPT));
        const unsigned short params[][7] = {
            {0,0,0,0,0,0,0}, {0,1,2,0xffff,0xffff,0xffff,0xffff},
            {7,11,13,1,0,0,1}, {21,31,41,0xa1a1,0xb2b2,0xc3c3,0xd4d4},
            {9,6,5,0xe66d,0xdeec,5,11}
        };
        for (unsigned i = 0; i < sizeof params / sizeof *params; ++i) {
            for (unsigned j = 0; j < 7; ++j) config[j] = params[i][j];
            lcong48(config); gx = word(config); a = word(config+3); c = config[6];
            chain(p);
            for (unsigned j = 0; j < 7; ++j) validate(config[j] == params[i][j]);
            for (unsigned j = 0; j < sizeof seeds / sizeof *seeds; ++j) {
                gx = (uint64_t)(uint32_t)seeds[j] * 65536 + 0x330e;
                srand48(seeds[j]); /* pinned musl retains custom a/c */
                unsigned short *old = seed48(p);
                validate(word(old) == gx); record(word(old));
                gx = word(p);
                validate(seed48(old) == old && word(old) == gx); record(word(old));
                chain(p);
            }
        }
    }
    validate(!munmap(mem, (size_t)pages*3));
    return 0;
}

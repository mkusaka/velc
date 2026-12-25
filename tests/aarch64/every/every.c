/* Digests of a function with one float argument over all 2^32 arguments.
 *
 * usage: every FUNCTION FIRST COUNT MODE [each]   MODE: 0 nearest, 1 up, 2 down, 3 to zero
 *
 * One line for each block of 2^20 arguments; with "each" one line for each
 * argument. A digest covers the bits of every result and the exceptions that
 * the call raised, in the order of the arguments. */
#define _GNU_SOURCE
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern int __signgam;
static uint64_t bits(float x) { union { float f; uint32_t u; } v = {x}; return v.u; }

#define ONE(X) X(acosf) X(acoshf) X(asinf) X(asinhf) X(atanf) X(atanhf) X(cbrtf) X(ceilf) X(cosf) X(coshf) \
    X(erff) X(erfcf) X(expf) X(exp2f) X(expm1f) X(exp10f) X(fabsf) X(floorf) X(j0f) X(j1f) X(y0f) X(y1f) \
    X(logf) X(log10f) X(log1pf) X(log2f) X(logbf) X(nearbyintf) X(rintf) X(roundf) X(significandf) X(sinf) \
    X(sinhf) X(sqrtf) X(tanf) X(tanhf) X(tgammaf) X(truncf)
#define WHOLE(X) X(ilogbf) X(lrintf) X(llrintf) X(lroundf) X(llroundf) X(__fpclassifyf) X(__signbitf) X(finitef)
#define MORE(X) X(sincosf) X(frexpf) X(modff) X(lgammaf)

int __fpclassifyf(float), __signbitf(float), finitef(float);

#define DECLARE(f) static uint64_t test_##f(float x) { return bits(f(x)); }
ONE(DECLARE)
#undef DECLARE
#define DECLARE(f) static uint64_t test_##f(float x) { return f(x); }
WHOLE(DECLARE)
static uint64_t test_sincosf(float x) { float s, c; sincosf(x, &s, &c); return bits(s) << 32 | bits(c); }
static uint64_t test_frexpf(float x) { int e = 77; uint64_t m = bits(frexpf(x, &e)); return m << 32 | (uint32_t)e; }
static uint64_t test_modff(float x) { float i; uint64_t f = bits(modff(x, &i)); return f << 32 | bits(i); }
static uint64_t test_lgammaf(float x) { signgam = 7; uint64_t y = bits(lgammaf(x)); return y << 32 | (uint32_t)signgam; }

static const struct { const char *name; uint64_t (*call)(float); } tests[] = {
#define ROW(f) {#f, test_##f},
    ONE(ROW) WHOLE(ROW) MORE(ROW)
};

static uint64_t flags(void) { uint64_t v; __asm__("mrs %0, fpsr" : "=r"(v)); return v & 0x9f; }
static void clear(void) { __asm__("msr fpsr, xzr"); }

int main(int argc, char **argv)
{
    if (argc < 5) {
        for (size_t i = 0; i < sizeof tests / sizeof *tests; i++) puts(tests[i].name);
        return 0;
    }
    uint64_t (*volatile call)(float) = 0;
    for (size_t i = 0; i < sizeof tests / sizeof *tests; i++)
        if (!strcmp(tests[i].name, argv[1])) call = tests[i].call;
    if (!call) return 2;
    uint64_t (*f)(float) = call;
    uint64_t at = strtoull(argv[2], 0, 0), end = at + strtoull(argv[3], 0, 0), digest = 0;
    int each = argc > 5;
    __asm__("msr fpcr, %0" :: "r"(strtoull(argv[4], 0, 0) << 22));
    clear();
    for (; at < end; at++) {
        union { uint32_t u; float f; } x = {(uint32_t)at};
        uint64_t y = f(x.f), e = flags();
        if (e) clear();
        if (each) printf("%08llx %016llx %02llx\n", (unsigned long long)at, (unsigned long long)y, (unsigned long long)e);
        digest = (digest ^ y ^ e << 57) * 0x9e3779b97f4a7c15u;
        digest ^= digest >> 29;
        if (!each && (at & 0xfffff) == 0xfffff) {
            printf("%03llx %016llx\n", (unsigned long long)(at >> 20), (unsigned long long)digest);
            digest = 0;
        }
    }
    return ferror(stdout) || fflush(stdout);
}

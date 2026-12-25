/* Digests of a function with one 32-bit argument over all 2^32 arguments.
 *
 * usage: every FUNCTION FIRST COUNT MODE [each]   MODE: 0 nearest, 1 up, 2 down, 3 to zero
 *        every GROUP                              the functions of "float", "character" or "text"
 *
 * FUNCTION@utf8 calls it in the locale C.UTF-8 and not in the initial one.
 *
 * One line for each block of 2^20 arguments; with "each" one line for each
 * argument. A digest covers the bits of every result and the exceptions that
 * the call raised, in the order of the arguments. */
#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <locale.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wchar.h>
#include <wctype.h>

extern int __signgam;
static uint64_t bits(float x) { union { float f; uint32_t u; } v = {x}; return v.u; }
static float number(uint32_t x) { union { uint32_t u; float f; } v = {x}; return v.f; }

#define ONE(X) X(acosf) X(acoshf) X(asinf) X(asinhf) X(atanf) X(atanhf) X(cbrtf) X(ceilf) X(cosf) X(coshf) \
    X(erff) X(erfcf) X(expf) X(exp2f) X(expm1f) X(exp10f) X(fabsf) X(floorf) X(j0f) X(j1f) X(y0f) X(y1f) \
    X(logf) X(log10f) X(log1pf) X(log2f) X(logbf) X(nearbyintf) X(rintf) X(roundf) X(significandf) X(sinf) \
    X(sinhf) X(sqrtf) X(tanf) X(tanhf) X(tgammaf) X(truncf)
#define WHOLE(X) X(ilogbf) X(lrintf) X(llrintf) X(lroundf) X(llroundf) X(__fpclassifyf) X(__signbitf) X(finitef)
#define MORE(X) X(sincosf) X(frexpf) X(modff) X(lgammaf)

int __fpclassifyf(float), __signbitf(float), finitef(float);

#define DECLARE(f) static uint64_t test_##f(uint32_t a) { return bits(f(number(a))); }
ONE(DECLARE)
#undef DECLARE
#define DECLARE(f) static uint64_t test_##f(uint32_t a) { return f(number(a)); }
WHOLE(DECLARE)
#undef DECLARE
static uint64_t test_sincosf(uint32_t a) { float x = number(a); float s, c; sincosf(x, &s, &c); return bits(s) << 32 | bits(c); }
static uint64_t test_frexpf(uint32_t a) { float x = number(a); int e = 77; uint64_t m = bits(frexpf(x, &e)); return m << 32 | (uint32_t)e; }
static uint64_t test_modff(uint32_t a) { float x = number(a); float i; uint64_t f = bits(modff(x, &i)); return f << 32 | bits(i); }
static uint64_t test_lgammaf(uint32_t a) { float x = number(a); signgam = 7; uint64_t y = bits(lgammaf(x)); return y << 32 | (uint32_t)signgam; }

/* The argument is a character, or the bytes of a string. */
#define CHARACTER(X) X(iswalnum) X(iswalpha) X(iswblank) X(iswcntrl) X(iswdigit) X(iswgraph) X(iswlower) \
    X(iswprint) X(iswpunct) X(iswspace) X(iswupper) X(iswxdigit) X(towlower) X(towupper) X(wcwidth) X(ffs)
#define LOCALE(X) X(wctob) X(btowc) X(wcrtomb) X(mbrtowc) X(mbstowcs)
#define DECLARE(f) static uint64_t test_##f(uint32_t a) { return (uint32_t)f(a); }
CHARACTER(DECLARE) DECLARE(wctob) DECLARE(btowc)
#undef DECLARE
static uint64_t mix(uint64_t a, uint64_t b) { a = (a ^ b) * 0x9e3779b97f4a7c15u; return a ^ a >> 31; }
static uint64_t test_wcrtomb(uint32_t a)
{
    union { char s[8]; uint64_t u; } out = {"velc..."};
    mbstate_t st = {0};
    errno = 0;
    size_t n = wcrtomb(out.s, a, &st);
    return mix(mix(out.u, n), errno);
}
/* Four bytes at once, and then what the state makes of a fifth. */
static uint64_t test_mbrtowc(uint32_t a)
{
    wchar_t one = 7, two = 7;
    mbstate_t st = {0};
    errno = 0;
    size_t n = mbrtowc(&one, (char *)&a, 4, &st);
    uint64_t r = mix(mix(mix(one, n), errno), !mbsinit(&st));
    if (n == (size_t)-1) return r;
    size_t m = mbrtowc(&two, "\x81", 1, &st);
    return mix(mix(mix(r, two), m), errno);
}
static uint64_t test_mbstowcs(uint32_t a)
{
    char s[5] = {0};
    wchar_t w[5] = {7, 7, 7, 7, 7};
    memcpy(s, &a, 4);
    errno = 0;
    uint64_t r = mix(mbstowcs(w, s, 5), errno);
    for (int i = 0; i < 5; i++) r = mix(r, w[i]);
    return r;
}

/* Printing and reading a float. Every value that a float has is exact in a
 * double, and nine digits identify it. */
#define TEXT(X) X(print) X(printhex) X(read)
static uint64_t text(const char *s, int n)
{
    uint64_t w[4] = {0};
    memcpy(w, s, n);
    return mix(mix(mix(w[0], w[1]), w[2]), w[3] ^ (uint64_t)n << 56);
}
static uint64_t test_print(uint32_t a) { char s[32]; return text(s, snprintf(s, sizeof s, "%.8e", number(a))); }
static uint64_t test_printhex(uint32_t a) { char s[32]; return text(s, snprintf(s, sizeof s, "%a", number(a))); }
static uint64_t test_read(uint32_t a)
{
    char s[32], *end;
    snprintf(s, sizeof s, "%.8e", number(a));
    __asm__("msr fpsr, xzr");
    errno = 0;
    float x = strtof(s, &end);
    return mix(bits(x), (uint64_t)errno << 8 | (end - s));
}

static const struct { const char *name; uint64_t (*call)(uint32_t); const char *group; int locale; } tests[] = {
#define ROW(f) {#f, test_##f, "float", 0},
    ONE(ROW) WHOLE(ROW) MORE(ROW)
#undef ROW
#define ROW(f) {#f, test_##f, "character", 0},
    CHARACTER(ROW)
#undef ROW
#define ROW(f) {#f, test_##f, "character", 0}, {#f "@utf8", test_##f, "character", 1},
    LOCALE(ROW)
#undef ROW
#define ROW(f) {#f, test_##f, "text", 0},
    TEXT(ROW)
};

static uint64_t flags(void) { uint64_t v; __asm__("mrs %0, fpsr" : "=r"(v)); return v & 0x9f; }
static void clear(void) { __asm__("msr fpsr, xzr"); }

int main(int argc, char **argv)
{
    if (argc < 5) {
        for (size_t i = 0; argc > 1 && i < sizeof tests / sizeof *tests; i++)
            if (!strcmp(tests[i].group, argv[1])) puts(tests[i].name);
        return argc < 2;
    }
    uint64_t (*volatile call)(uint32_t) = 0;
    for (size_t i = 0; i < sizeof tests / sizeof *tests; i++)
        if (!strcmp(tests[i].name, argv[1])) {
            call = tests[i].call;
            if (tests[i].locale && !setlocale(LC_ALL, "C.UTF-8")) return 3;
        }
    if (!call) return 2;
    uint64_t (*f)(uint32_t) = call;
    uint64_t at = strtoull(argv[2], 0, 0), end = at + strtoull(argv[3], 0, 0), digest = 0;
    int each = argc > 5;
    __asm__("msr fpcr, %0" :: "r"(strtoull(argv[4], 0, 0) << 22));
    clear();
    for (; at < end; at++) {
        uint64_t y = f((uint32_t)at), e = flags();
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

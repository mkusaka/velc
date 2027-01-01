/* Measurement-only bridge for the pinned musl ring algorithm. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include <locale.h>
#include <wchar.h>
#include <wctype.h>

struct RingInput {
    const void *data;
    size_t len, pos;
    bool wide, text, eof;
};

static inline int ring_get(struct RingInput *f)
{
    size_t i = f->pos;
    if (i < f->len) {
        f->pos = i+1;
        if (!f->wide) return ((const unsigned char *)f->data)[i];
        unsigned c = ((const wchar_t *)f->data)[i];
        return c < 128 ? (int)c : '@';
    }
    if (f->text && i == f->len) {
        f->pos = i+1;
        return 0;
    }
    f->eof = true;
    return -1;
}

static inline void ring_unget(struct RingInput *f)
{
    if (!f->eof && f->pos) f->pos--;
}

#define shgetc(f) ring_get(f)
#define shunget(f) ring_unget(f)
#define shlim(f,lim) ((void)(lim), (f)->pos=0)
static inline bool ring_space(int c) { return c==32 || (unsigned)(c-9)<5; }
#define isspace(c) ring_space(c)

#include "ring-algorithm.inc"

__attribute__((visibility("hidden")))
extern size_t __velc_ring_fast(const unsigned char *, size_t, int, uint64_t *);

static long double ring_text(const char *s, size_t len, char **p, int precision)
{
    struct RingInput f = {s, len, 0, false, true, false};
    long double value = ring_scan(&f, precision, 1);
    if (p) *p = (char *)s+f.pos;
    return value;
}

float strtof(const char *s, char **p)
{
    uint64_t bits;
    size_t len = strlen(s);
    size_t n = __velc_ring_fast((const unsigned char *)s, len, 0, &bits);
    if (!n) return (float)ring_text(s, len, p, 0);
    if (p) *p = (char *)s+n;
    uint32_t low = bits;
    float v;
    memcpy(&v, &low, sizeof v);
    return v;
}

double strtod(const char *s, char **p)
{
    uint64_t bits;
    size_t len = strlen(s);
    size_t n = __velc_ring_fast((const unsigned char *)s, len, 1, &bits);
    if (!n) return (double)ring_text(s, len, p, 1);
    if (p) *p = (char *)s+n;
    double v;
    memcpy(&v, &bits, sizeof v);
    return v;
}

double atof(const char *s) { return strtod(s, 0); }
long double strtold(const char *s, char **p) { return ring_text(s, strlen(s), p, 2); }
float strtof_l(const char *s, char **p, locale_t l) { (void)l; return strtof(s,p); }
double strtod_l(const char *s, char **p, locale_t l) { (void)l; return strtod(s,p); }
long double strtold_l(const char *s, char **p, locale_t l) { (void)l; return strtold(s,p); }
extern __typeof(strtof_l) __strtof_l __attribute__((weak, alias("strtof_l")));
extern __typeof(strtod_l) __strtod_l __attribute__((weak, alias("strtod_l")));
extern __typeof(strtold_l) __strtold_l __attribute__((weak, alias("strtold_l")));

static long double ring_wide(const wchar_t *s, wchar_t **p, int precision)
{
    const wchar_t *start=s;
    while (*start && iswspace(*start)) start++;
    struct RingInput f = {start, wcslen(start), 0, true, true, false};
    long double value = ring_scan(&f, precision, 1);
    if (p) *p = (wchar_t *)(f.pos ? start+f.pos : s);
    return value;
}
float wcstof(const wchar_t *s, wchar_t **p) { return ring_wide(s,p,0); }
double wcstod(const wchar_t *s, wchar_t **p) { return ring_wide(s,p,1); }
long double wcstold(const wchar_t *s, wchar_t **p) { return ring_wide(s,p,2); }

__attribute__((visibility("hidden")))
size_t __velc_scan_float(const unsigned char *s, size_t len, bool is_double, bool narrow, uint64_t *out)
{
    if (narrow) {
        size_t n = __velc_ring_fast(s,len,is_double|2,out);
        if (n) return n;
    }
    struct RingInput f = {s,len,0,false,false,false};
    long double value = ring_scan(&f,is_double,0);
    if (!narrow) *out=0;
    else if (is_double) { double x=value; memcpy(out,&x,sizeof x); }
    else { float x=value; *out=0; memcpy(out,&x,sizeof x); }
    return f.pos;
}

static inline void ring_store(long double v, uint64_t out[2])
{
    out[1] = 0;
    memcpy(out, &v, 10);
}

__attribute__((visibility("hidden")))
size_t __velc_scan_float80(const unsigned char *s,size_t len,uint64_t out[2])
{
    struct RingInput f = {s,len,0,false,false,false};
    ring_store(ring_scan(&f,2,0), out);
    return f.pos;
}

__attribute__((visibility("hidden")))
void __velc_scan_limbs(uint32_t x[KMAX],size_t limbs,uint32_t digits,int64_t point,bool negative,uint64_t out[2])
{
    size_t j=limbs+(digits!=0);
    while (j && !x[j-1]) j--;
    int last=0;
    if (j) {
        int cells=(j-1)*9+((digits && j==limbs+1) ? digits : 9);
        for (uint32_t v=x[j-1]; v%10==0; v/=10) cells--;
        last=cells;
    }
    ring_store(ring_round(x,limbs,digits,point,9*limbs+digits,last,64,-16445,negative?-1:1),out);
}

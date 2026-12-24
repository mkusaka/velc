/* Micro benchmarks. usage: bench CASE ITERATIONS [SAMPLES]
 * prints the nanoseconds per operation of every sample. "bench list" prints
 * the case names. One object is linked with each C library. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <pthread.h>
#include <regex.h>
#include <semaphore.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

typedef uint64_t (*Fn)(long n, long a, long b);
struct Case { const char *name; Fn fn; long a, b; };
static unsigned char *buf, *other;
static volatile uint64_t sink;
/* Called through a pointer that the compiler cannot see through. */
#define P(f) __typeof__(&f) volatile v_##f = f; __typeof__(&f) f = v_##f

static uint64_t b_memcpy(long n, long len, long off) { P(memcpy); while (n--) memcpy(buf + off, other + (off >> 4), len); return buf[0]; }
static uint64_t b_memmove(long n, long len, long off) { P(memmove); while (n--) memmove(buf + 16 + off, buf, len); return buf[0]; }
static uint64_t b_memset(long n, long len, long off) { P(memset); while (n--) memset(buf + off, n, len); return buf[0]; }
static uint64_t b_memcmp(long n, long len, long off) { P(memcmp); uint64_t r = 0; while (n--) r += memcmp(buf + off, other, len); return r; }
static uint64_t b_memchr(long n, long len, long off) { P(memchr); uint64_t r = 0; while (n--) r += (uintptr_t)memchr(buf + off, 1, len); return r; }
static void text(long len, long off) { memset(buf, 'a', len + off); buf[len + off] = 0; memset(other, 'a', len); other[len] = 0; }
static uint64_t b_strlen(long n, long len, long off) { P(strlen); text(len, off); uint64_t r = 0; while (n--) r += strlen((char *)buf + off); return r; }
static uint64_t b_strcmp(long n, long len, long off) { P(strcmp); text(len, off); uint64_t r = 0; while (n--) r += strcmp((char *)buf + off, (char *)other); return r; }
static uint64_t b_strchr(long n, long len, long off) { P(strchr); text(len, off); uint64_t r = 0; while (n--) r += (uintptr_t)strchr((char *)buf + off, 'b'); return r; }
static uint64_t b_strrchr(long n, long len, long off) { P(strrchr); text(len, off); uint64_t r = 0; while (n--) r += (uintptr_t)strrchr((char *)buf + off, 'b'); return r; }
static uint64_t b_strcpy(long n, long len, long off) { P(strcpy); text(len, off); while (n--) strcpy((char *)buf + off, (char *)other); return buf[0]; }
static uint64_t b_strstr(long n, long len, long k) {
	P(strstr);
	static const char word[] = "the quick brown fox jumps over the lazy dog and runs away ";
	for (long i = 0; i < len; i++) buf[i] = word[i % (sizeof word - 1)];
	buf[len] = 0;
	for (long i = 0; i < k; i++) other[i] = word[(i + 4) % (sizeof word - 1)];
	other[k - 1] = 'z'; other[k] = 0;
	uint64_t r = 0; while (n--) r += (uintptr_t)strstr((char *)buf, (char *)other); return r;
}
static uint64_t b_strtok(long n, long a, long b) {
	uint64_t r = 0;
	while (n--) { char s[] = "alpha,beta;gamma delta,epsilon", *q; for (char *p = strtok_r(s, ",; ", &q); p; p = strtok_r(0, ",; ", &q)) r += *p; }
	return r;
}
static uint64_t b_wcslen(long n, long len, long b) { P(wcslen); wchar_t *w = (wchar_t *)buf; for (long i = 0; i < len; i++) w[i] = 'a'; w[len] = 0; uint64_t r = 0; while (n--) r += wcslen(w); return r; }
static uint64_t b_mbstowcs(long n, long wide, long b) {
	const char *s = wide ? "\xe3\x81\x82\xe3\x81\x84\xe3\x81\x86\xe3\x81\x88\xe3\x81\x8a\xe3\x82\xab\xe3\x82\xad" : "plain ascii text of 32 characters";
	wchar_t w[64]; uint64_t r = 0; while (n--) r += mbstowcs(w, s, 64); return r;
}

static int by_int(const void *a, const void *b) { int x = *(const int *)a, y = *(const int *)b; return (x > y) - (x < y); }
static uint64_t b_qsort(long n, long len, long sorted) {
	int *v = (int *)buf, *s = (int *)other; uint32_t x = 1;
	for (long i = 0; i < len; i++) s[i] = sorted ? i : (int)(x = x * 1664525 + 1013904223);
	while (n--) { memcpy(v, s, len * sizeof *v); qsort(v, len, sizeof *v, by_int); }
	return v[0];
}
static uint64_t b_bsearch(long n, long len, long b) {
	int *v = (int *)buf; for (long i = 0; i < len; i++) v[i] = 2 * i;
	uint64_t r = 0; while (n--) { int k = n * 7919 % (2 * len); r += (uintptr_t)bsearch(&k, v, len, sizeof *v, by_int); } return r;
}

static const char *const INTS[] = {"0", "42", "-1234567", "9223372036854775807", "0x7fffabcd"};
static uint64_t b_strtol(long n, long which, long base) { uint64_t r = 0; while (n--) r += strtol(INTS[which], 0, base); return r; }
static const char *const REALS[] = {"1", "3.14159", "0.1", "1e10", "123456.789e-7", "3.14159265358979323846264338327950288",
	"2.2250738585072014e-308", "1.7976931348623157e308", "0x1.921fb54442d18p+1", "123456789012345678901234567890e-10"};
static uint64_t b_strtod(long n, long which, long b) { double r = 0; while (n--) r += strtod(REALS[which], 0); return r != 0; }
static uint64_t b_strtold(long n, long which, long b) { long double r = 0; while (n--) r += strtold(REALS[which], 0); return r != 0; }
static uint64_t b_atoi(long n, long a, long b) { uint64_t r = 0; while (n--) r += atoi("12345"); return r; }

static uint64_t b_print_int(long n, long a, long b) { char s[128]; uint64_t r = 0; while (n--) r += snprintf(s, sizeof s, "%d %u %lx", (int)n, 77u, n * 99); return r; }
static uint64_t b_print_str(long n, long a, long b) { char s[128]; uint64_t r = 0; while (n--) r += snprintf(s, sizeof s, "%s: %-10s|%c", "name", "value", 'x'); return r; }
static const double VALUES[] = {0.5, 3.141592653589793, 123456.789, 1.2345678901234567e301, 1.2345678901234567e-301};
static const char *const FORMATS[] = {"%g", "%.17g", "%f", "%.2f", "%e", "%a"};
static uint64_t b_print_real(long n, long f, long v) { char s[512]; uint64_t r = 0; while (n--) r += snprintf(s, sizeof s, FORMATS[f], VALUES[v]); return r; }
static uint64_t b_print_long(long n, long a, long b) { char s[8192]; uint64_t r = 0; long double v = b ? 0x1.23456789p-16000L : 3.14159265358979323846L; while (n--) r += snprintf(s, sizeof s, a ? "%.33Lg" : "%Lf", v); return r; }
static uint64_t b_sscanf(long n, long a, long b) {
	uint64_t r = 0; int i, j; char s[32]; double d;
	while (n--) r += a ? sscanf("3.25 word", "%lf %31s", &d, s) : sscanf("12 -345 abc", "%d %d %31s", &i, &j, s);
	return r;
}

static uint64_t b_malloc(long n, long size, long b) { P(malloc); P(free); while (n--) free(malloc(size)); return 0; }
static uint64_t mix(long n, unsigned x) {
	void *slot[256] = {0};
	while (n--) { x = x * 1664525 + 1013904223; unsigned i = x >> 24; free(slot[i]); slot[i] = malloc((x >> 8 & 1023) + 1); *(char *)slot[i] = 1; }
	for (int i = 0; i < 256; i++) free(slot[i]);
	return x;
}
static uint64_t b_malloc_mix(long n, long a, long b) { return mix(n, 1); }
static long each;
static void *mixer(void *p) { mix(each, (uintptr_t)p); return 0; }
static uint64_t b_malloc_threads(long n, long threads, long b) {
	pthread_t t[16]; each = n / threads;
	for (long i = 0; i < threads; i++) pthread_create(t + i, 0, mixer, (void *)(i + 1));
	for (long i = 0; i < threads; i++) pthread_join(t[i], 0);
	return 0;
}
static uint64_t b_realloc(long n, long a, long b) { while (n--) { char *p = 0; for (size_t s = 16; s <= 65536; s *= 2) { p = realloc(p, s); p[s - 1] = 1; } free(p); } return 0; }
static uint64_t b_calloc(long n, long size, long b) { uint64_t r = 0; while (n--) { char *p = calloc(1, size); r += p[size / 2]; free(p); } return r; }

static FILE *scratch(void) { char name[] = "/dev/shm/bench.XXXXXX"; int fd = mkstemp(name); unlink(name); return fdopen(fd, "w+"); }
static FILE *null(void) { static FILE *f; if (!f) f = fopen("/dev/null", "w"); return f; }
static uint64_t b_putc(long n, long a, long b) { FILE *f = null(); while (n--) putc('x', f); return fflush(f); }
static uint64_t b_fwrite(long n, long size, long b) { FILE *f = null(); while (n--) fwrite(buf, 1, size, f); return fflush(f); }
static uint64_t b_fprintf(long n, long a, long b) { FILE *f = null(); while (n--) fprintf(f, "%ld %s\n", n, "line"); return fflush(f); }
/* Made by the first, unmeasured call. */
static FILE *lines(void) { static FILE *f; if (!f) { f = scratch(); for (int i = 0; i < 4096; i++) fprintf(f, "line %d of a file with some text in it\n", i); } return f; }
static uint64_t b_getc(long n, long a, long b) { FILE *f = lines(); rewind(f); uint64_t r = 0; while (n--) { int c = getc(f); if (c < 0) rewind(f); r += c; } return r; }
static uint64_t b_fgets(long n, long a, long b) { FILE *f = lines(); rewind(f); char s[128]; uint64_t r = 0; while (n--) { if (!fgets(s, sizeof s, f)) rewind(f); r += *s; } return r; }
static uint64_t b_getline(long n, long a, long b) { FILE *f = lines(); rewind(f); char *s = 0; size_t m = 0; uint64_t r = 0; while (n--) { if (getline(&s, &m, f) < 0) rewind(f); r += *s; } free(s); return r; }
static uint64_t b_fread(long n, long size, long b) { FILE *f = lines(); rewind(f); uint64_t r = 0; while (n--) { if (fread(buf, 1, size, f) < (size_t)size) rewind(f); r += *buf; } return r; }
static uint64_t b_fseek(long n, long a, long b) { FILE *f = lines(); uint64_t r = 0; while (n--) { fseek(f, n * 997 % 100000, SEEK_SET); r += getc(f); } return r; }

static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static sem_t s1, s2;
static uint64_t b_mutex(long n, long a, long b) { while (n--) { pthread_mutex_lock(&m); pthread_mutex_unlock(&m); } return 0; }
static uint64_t b_rwlock(long n, long a, long b) { while (n--) { pthread_rwlock_rdlock(&rw); pthread_rwlock_unlock(&rw); } return 0; }
static uint64_t b_sem(long n, long a, long b) { sem_init(&s1, 0, 0); while (n--) { sem_post(&s1); sem_wait(&s1); } return 0; }
static uint64_t shared;
static void *locker(void *p) { for (long i = each; i--; ) { pthread_mutex_lock(&m); shared++; pthread_mutex_unlock(&m); } return 0; }
static uint64_t b_contended(long n, long threads, long b) {
	pthread_t t[16]; each = n / threads;
	for (long i = 0; i < threads; i++) pthread_create(t + i, 0, locker, 0);
	for (long i = 0; i < threads; i++) pthread_join(t[i], 0);
	return shared;
}
static void *ponger(void *p) { for (long i = each; i--; ) { sem_wait(&s1); sem_post(&s2); } return 0; }
static uint64_t b_pingpong(long n, long a, long b) {
	pthread_t t; each = n; sem_init(&s1, 0, 0); sem_init(&s2, 0, 0); pthread_create(&t, 0, ponger, 0);
	while (n--) { sem_post(&s1); sem_wait(&s2); }
	pthread_join(t, 0); return 0;
}
static long turn;
static void *flipper(void *p) { pthread_mutex_lock(&m); for (long i = each; i--; ) { while (turn != 1) pthread_cond_wait(&c, &m); turn = 0; pthread_cond_signal(&c); } pthread_mutex_unlock(&m); return 0; }
static uint64_t b_cond(long n, long a, long b) {
	pthread_t t; each = n; pthread_create(&t, 0, flipper, 0); pthread_mutex_lock(&m);
	while (n--) { turn = 1; pthread_cond_signal(&c); while (turn) pthread_cond_wait(&c, &m); }
	pthread_mutex_unlock(&m); pthread_join(t, 0); return 0;
}
static void *nothing(void *p) { return p; }
static uint64_t b_thread(long n, long a, long b) { while (n--) { pthread_t t; pthread_create(&t, 0, nothing, 0); pthread_join(t, 0); } return 0; }
static pthread_once_t once = PTHREAD_ONCE_INIT;
static void init(void) {}
static uint64_t b_once(long n, long a, long b) { while (n--) pthread_once(&once, init); return 0; }
static uint64_t b_tsd(long n, long a, long b) { pthread_key_t k; pthread_key_create(&k, 0); uint64_t r = 0; while (n--) { pthread_setspecific(k, buf); r += (uintptr_t)pthread_getspecific(k); } return r; }

static uint64_t b_spawn(long n, long a, long b) { while (n--) { int st; pid_t p = fork(); if (!p) _exit(0); waitpid(p, &st, 0); } return 0; }
static uint64_t b_system(long n, long a, long b) { while (n--) if (system(":")) exit(1); return 0; }
static uint64_t b_clock(long n, long a, long b) { struct timespec t; uint64_t r = 0; while (n--) { clock_gettime(CLOCK_MONOTONIC, &t); r += t.tv_nsec; } return r; }
static uint64_t b_getenv(long n, long a, long b) { uint64_t r = 0; while (n--) r += (uintptr_t)getenv("NOT_THERE"); return r; }
static uint64_t b_localtime(long n, long a, long b) { setenv("TZ", a ? "EST5EDT,M3.2.0,M11.1.0" : "UTC0", 1); struct tm t; uint64_t r = 0; while (n--) { time_t x = 1700000000 + n * 1000; localtime_r(&x, &t); r += t.tm_min; } return r; }
static uint64_t b_mktime(long n, long a, long b) { setenv("TZ", "EST5EDT,M3.2.0,M11.1.0", 1); uint64_t r = 0; while (n--) { struct tm t = {.tm_year = 124, .tm_mon = n % 12, .tm_mday = 5, .tm_isdst = -1}; r += mktime(&t); } return r; }
static uint64_t b_strftime(long n, long a, long b) { struct tm t = {.tm_year = 124, .tm_mon = 3, .tm_mday = 5}; char s[64]; uint64_t r = 0; while (n--) r += strftime(s, sizeof s, "%Y-%m-%d %H:%M:%S %a", &t); return r; }
static uint64_t b_regcomp(long n, long a, long b) { while (n--) { regex_t r; if (regcomp(&r, "^([a-z]+)[0-9]*(foo|bar)+$", REG_EXTENDED)) exit(1); regfree(&r); } return 0; }
static uint64_t b_regexec(long n, long back, long b) {
	regex_t r; regmatch_t g[4]; uint64_t t = 0;
	if (regcomp(&r, back ? "([a-z]+) \\1" : "([a-z]+)@([a-z]+)\\.(com|org)", REG_EXTENDED)) exit(1);
	const char *s = back ? "one two three four five five six" : "please write to someone@example.org for more";
	while (n--) t += regexec(&r, s, 4, g, 0) + g[1].rm_so;
	regfree(&r); return t;
}

typedef double (*Real)(double); typedef float (*Single)(float); typedef long double (*Long)(long double);
static const Real REAL[] = {exp, log, sin, cos, tan, sqrt, atan, cbrt, exp2, log10, sinh, tgamma, floor};
static const Single SINGLE[] = {expf, logf, sinf, cosf, sqrtf};
static const Long LONG[] = {expl, logl, sinl, sqrtl};
static uint64_t b_real(long n, long f, long range) { Real g = REAL[f]; double r = 0, x = range ? 1e6 : 0.1; for (long i = 0; i < n; i++) r += g(x + (i & 1023) * 0.013); return r != 0; }
static uint64_t b_single(long n, long f, long b) { Single g = SINGLE[f]; float r = 0; for (long i = 0; i < n; i++) r += g(0.1f + (i & 1023) * 0.013f); return r != 0; }
static uint64_t b_long(long n, long f, long b) { Long g = LONG[f]; long double r = 0; for (long i = 0; i < n; i++) r += g(0.1L + (i & 1023) * 0.013L); return r != 0; }
static uint64_t b_pow(long n, long a, long b) { double r = 0; for (long i = 0; i < n; i++) r += pow(0.1 + (i & 1023) * 0.013, 2.7); return r != 0; }
static uint64_t b_fmod(long n, long a, long b) { double r = 0; for (long i = 0; i < n; i++) r += fmod(a ? 1e300 : 1e3 + i, 3.7); return r != 0; }

#define SIZES(name, fn) {name "/0", fn, 0, 0}, {name "/7", fn, 7, 0}, {name "/16", fn, 16, 0}, {name "/33+1", fn, 33, 1}, \
	{name "/100", fn, 100, 0}, {name "/256+3", fn, 256, 3}, {name "/1k", fn, 1024, 0}, {name "/4k+5", fn, 4096, 5}, \
	{name "/64k", fn, 65536, 0}, {name "/1M+17", fn, 1 << 20, 17}
static const struct Case CASES[] = {
	SIZES("memcpy", b_memcpy), SIZES("memmove", b_memmove), SIZES("memset", b_memset), SIZES("memcmp", b_memcmp),
	SIZES("memchr", b_memchr), SIZES("strlen", b_strlen), SIZES("strcmp", b_strcmp), SIZES("strchr", b_strchr),
	{"strrchr/100", b_strrchr, 100, 0}, {"strcpy/16", b_strcpy, 16, 0}, {"strcpy/1k", b_strcpy, 1024, 1},
	{"strstr/1k,4", b_strstr, 1000, 4}, {"strstr/1k,12", b_strstr, 1000, 12}, {"strstr/64k,40", b_strstr, 65536, 40},
	{"strtok_r", b_strtok}, {"wcslen/100", b_wcslen, 100}, {"mbstowcs/ascii", b_mbstowcs, 0}, {"mbstowcs/utf8", b_mbstowcs, 1},
	{"qsort/16", b_qsort, 16}, {"qsort/1k", b_qsort, 1000}, {"qsort/1k-sorted", b_qsort, 1000, 1}, {"bsearch/1k", b_bsearch, 1000},
	{"strtol/42", b_strtol, 1, 10}, {"strtol/long", b_strtol, 3, 10}, {"strtol/hex", b_strtol, 4, 0}, {"atoi", b_atoi},
	{"strtod/1", b_strtod, 0}, {"strtod/3.14159", b_strtod, 1}, {"strtod/1e10", b_strtod, 3}, {"strtod/e-7", b_strtod, 4},
	{"strtod/36digits", b_strtod, 5}, {"strtod/min", b_strtod, 6}, {"strtod/max", b_strtod, 7}, {"strtod/hex", b_strtod, 8}, {"strtod/30digits", b_strtod, 9},
	{"strtold/3.14159", b_strtold, 1}, {"strtold/36digits", b_strtold, 5}, {"strtold/min", b_strtold, 6},
	{"printf/int", b_print_int}, {"printf/string", b_print_str},
	{"printf/%g", b_print_real, 0, 0}, {"printf/%.17g", b_print_real, 1, 1}, {"printf/%f", b_print_real, 2, 2}, {"printf/%.2f", b_print_real, 3, 2},
	{"printf/%e", b_print_real, 4, 1}, {"printf/%a", b_print_real, 5, 1}, {"printf/%.17g-large", b_print_real, 1, 3}, {"printf/%.17g-small", b_print_real, 1, 4},
	{"printf/%f-large", b_print_real, 2, 3}, {"printf/%Lf", b_print_long, 0, 0}, {"printf/%.33Lg", b_print_long, 1, 0}, {"printf/%.33Lg-small", b_print_long, 1, 1},
	{"sscanf/int", b_sscanf, 0}, {"sscanf/real", b_sscanf, 1},
	{"malloc/16", b_malloc, 16}, {"malloc/1000", b_malloc, 1000}, {"malloc/100k", b_malloc, 100000}, {"malloc/1M", b_malloc, 1 << 20},
	{"malloc/mix", b_malloc_mix}, {"malloc/mix-4-threads", b_malloc_threads, 4}, {"realloc/grow", b_realloc}, {"calloc/4k", b_calloc, 4096},
	{"stdio/putc", b_putc}, {"stdio/fwrite-16", b_fwrite, 16}, {"stdio/fwrite-4k", b_fwrite, 4096}, {"stdio/fprintf", b_fprintf},
	{"stdio/getc", b_getc}, {"stdio/fgets", b_fgets}, {"stdio/getline", b_getline}, {"stdio/fread-16", b_fread, 16}, {"stdio/fread-4k", b_fread, 4096}, {"stdio/fseek", b_fseek},
	{"sync/mutex", b_mutex}, {"sync/rwlock", b_rwlock}, {"sync/sem", b_sem}, {"sync/contended-4", b_contended, 4}, {"sync/once", b_once}, {"sync/tsd", b_tsd},
	{"sync/sem-pingpong", b_pingpong}, {"sync/cond-pingpong", b_cond}, {"sync/create-join", b_thread},
	{"process/fork", b_spawn}, {"process/system", b_system}, {"clock_gettime", b_clock}, {"getenv", b_getenv},
	{"localtime_r/UTC", b_localtime, 0}, {"localtime_r/EST5EDT", b_localtime, 1}, {"mktime", b_mktime}, {"strftime", b_strftime},
	{"regcomp", b_regcomp}, {"regexec", b_regexec, 0}, {"regexec/backref", b_regexec, 1},
	{"exp", b_real, 0}, {"log", b_real, 1}, {"sin", b_real, 2}, {"sin/large", b_real, 2, 1}, {"cos", b_real, 3}, {"tan", b_real, 4}, {"sqrt", b_real, 5}, {"atan", b_real, 6},
	{"cbrt", b_real, 7}, {"exp2", b_real, 8}, {"log10", b_real, 9}, {"sinh", b_real, 10}, {"tgamma", b_real, 11}, {"floor", b_real, 12}, {"pow", b_pow},
	{"fmod", b_fmod, 0}, {"fmod/far", b_fmod, 1}, {"expf", b_single, 0}, {"logf", b_single, 1}, {"sinf", b_single, 2}, {"cosf", b_single, 3}, {"sqrtf", b_single, 4},
	{"expl", b_long, 0}, {"logl", b_long, 1}, {"sinl", b_long, 2}, {"sqrtl", b_long, 3},
};
#define COUNT (sizeof CASES / sizeof *CASES)
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }

int main(int argc, char **argv)
{
	if (argc < 3) {
		for (size_t i = 0; i < COUNT; i++) puts(CASES[i].name);
		return 0;
	}
	size_t i = 0;
	while (i < COUNT && strcmp(CASES[i].name, argv[1])) i++;
	if (i == COUNT) return 2;
	long n = atol(argv[2]), samples = argc > 3 ? atol(argv[3]) : 5;
	/* Both buffers start at a page, are present, and share no cache set by accident. */
	size_t size = (2 << 20) + 65536;
	unsigned char *p = mmap(0, 2 * size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	if (p == MAP_FAILED) return 3;
	buf = p; other = p + size;
	for (size_t j = 0; j < 2 * size; j += 4096) p[j] = 0;
	sink += CASES[i].fn(1, CASES[i].a, CASES[i].b);
	sink += CASES[i].fn(n / 4 + 1, CASES[i].a, CASES[i].b);
	while (samples--) {
		memset(p, 0, 2 * size);
		double t = now();
		sink += CASES[i].fn(n, CASES[i].a, CASES[i].b);
		printf("%.3f\n", (now() - t) / n);
	}
	return 0;
}

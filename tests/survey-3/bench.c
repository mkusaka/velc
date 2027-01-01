#define _GNU_SOURCE
#include <assert.h>
#include <dirent.h>
#include <crypt.h>
#include <iconv.h>
#include <pthread.h>
#include <semaphore.h>
#include <unistd.h>
#include <libgen.h>

static void *echo(void *p) { return p; }
#include <math.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

static uint64_t now(void) {
    struct timespec t;
    assert(!clock_gettime(CLOCK_MONOTONIC, &t));
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

/* A separate untimed invocation checks every case before any library is timed. */
#define RUN(name, count, op, check) do { \
    int n = timed ? (count) : 1; \
    uint64_t start = timed ? now() : 0; \
    for (int i = 0; i < n; i++) { __asm__ volatile("" ::: "memory"); op; } \
    uint64_t elapsed = timed ? now() - start : 0; \
    assert(check); \
    if (timed) printf("%s%s %lu %d\n", name, suffix, (unsigned long)elapsed, n); \
    else printf("%s%s OK %s\n", name, suffix, #check); \
} while (0)

static int midnight(const struct tm *t) {
    return t && t->tm_year == 124 && !t->tm_mon && t->tm_mday == 1 && t->tm_wday == 1 &&
           !t->tm_yday && !t->tm_hour && !t->tm_min && !t->tm_sec && !t->tm_isdst;
}

static int cmp(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
static _Alignas(64) char a[100064], b[100064];
static char input[128];

int main(int argc, char **argv) {
    int timed = argc > 1, value = 0;
    volatile int r;
    char suffix[32] = "", out[128], *p, *line = NULL;
    char *volatile result;
    size_t cap = 0;
    for (int i = 0; i < 8; i++) memcpy(input + 16*i, "123456789012345\n", 16);
    FILE *f = fopen("input", "r");
    assert(f);
    RUN("getc", 524288, r = getc(f), r == (timed ? '\n' : '1'));
    if (!timed) printf("value %d\n", r);
    rewind(f);
    RUN("fgets", 32768, p = fgets(out, sizeof out, f), p == out && !strcmp(out, "123456789012345\n"));
    if (!timed) printf("value %s", out);
    rewind(f);
    RUN("fread", 8192, r = fread(out, 1, 128, f), r == 128 && !memcmp(out, input, 128));
    if (!timed) printf("value %d %.16s\n", r, out);
    rewind(f);
    RUN("getline", 32768, r = getline(&line, &cap, f), r == 16 && !strcmp(line, "123456789012345\n"));
    if (!timed) printf("value %d %s", r, line);
    free(line);
    rewind(f);
    long num;
    RUN("fscanf", 16384, r = fscanf(f, "%ld", &num), r == 1 && num == 123456789012345L);
    if (!timed) printf("value %d %ld\n", r, num);
    fclose(f);
    RUN("int", 32768, r = snprintf(out, sizeof out, "%d", -123456), r == 7 && !strcmp(out, "-123456"));
    if (!timed) printf("value %d %s\n", r, out);
    RUN("str", 32768, r = snprintf(out, sizeof out, "%s", "example"), r == 7 && !strcmp(out, "example"));
    if (!timed) printf("value %d %s\n", r, out);
    RUN("dbl", 8192, r = snprintf(out, sizeof out, "%.6f", 3.14159265), r == 8 && !strcmp(out, "3.141593"));
    if (!timed) printf("value %d %s\n", r, out);
    RUN("strtol", 65536, num = strtol("-123456789!", &p, 10), num == -123456789 && *p == '!');
    if (!timed) printf("value %ld %s\n", num, p);
    volatile double d;
    RUN("strtod", 16384, d = strtod("3.14159265!", &p), d == 3.14159265 && *p == '!');
    if (!timed) printf("value %.17g %s\n", d, p);
    int v[256], src[256], key = 179, *found;
    for (int i = 0; i < 256; i++) src[i] = i*73 % 256;
    RUN("qsort", 512, memcpy(v, src, sizeof v); qsort(v, 256, sizeof(int), cmp), v[0] == 0);
    for (int i = 0; i < 256; i++) assert(v[i] == i);
    RUN("bsearch", 131072, found = bsearch(&key, v, 256, sizeof(int), cmp), found == v+key);
    if (!timed) printf("value %td\n", found-v);
    RUN("exp", 262144, d = exp(0.5), d == 1.6487212707001282);
    if (!timed) printf("value %.17g\n", d);
    RUN("log", 262144, d = log(0.5), d == -0.6931471805599453);
    if (!timed) printf("value %.17g\n", d);
    RUN("pow", 131072, d = pow(1.5, 2.5), d == 2.7556759606310752);
    if (!timed) printf("value %.17g\n", d);
    RUN("sin", 262144, d = sin(0.5), d == 0.479425538604203);
    if (!timed) printf("value %.17g\n", d);
    RUN("cos", 262144, d = cos(0.5), d == 0.8775825618903728);
    if (!timed) printf("value %.17g\n", d);
    struct timespec t;
    uint64_t before = now();
    RUN("clock_gettime", 65536, r = clock_gettime(CLOCK_MONOTONIC, &t), !r && t.tv_nsec >= 0 && t.tv_nsec < 1000000000 && (uint64_t)t.tv_sec*1000000000+t.tv_nsec >= before);
    time_t stamp = 1704067200, back;
    struct tm *tm;
    RUN("localtime", 32768, tm = localtime(&stamp), midnight(tm));
    struct tm copy = *tm;
    RUN("strftime", 8192, r = strftime(out, sizeof out, "%F %T", &copy), r == 19 && !strcmp(out, "2024-01-01 00:00:00"));
    RUN("mktime", 8192, back = mktime(&copy), back == stamp && midnight(&copy));
    if (!timed) printf("value %s %ld\n", out, (long)back);
    DIR *dir = opendir("files");
    assert(dir);
    struct dirent *e;
    RUN("readdir", 512, rewinddir(dir); value = 0; while ((e = readdir(dir))) value += e->d_name[0] == 'x', value == 128);
    if (!timed) {
        rewinddir(dir);
        while ((e = readdir(dir))) printf("entry %s\n", e->d_name);
    }
    closedir(dir);
    regex_t re;
    regmatch_t match;
    RUN("regcomp", 1024, r = regcomp(&re, "[a-z]+[0-9]+", REG_EXTENDED); if (!r) regfree(&re), !r);
    assert(!regcomp(&re, "[a-z]+[0-9]+", REG_EXTENDED));
    RUN("regexec", 4096, r = regexec(&re, "--abc123!", 1, &match, 0), !r && match.rm_so == 2 && match.rm_eo == 8);
    if (!timed) printf("value %d %ld %ld\n", r, (long)match.rm_so, (long)match.rm_eo);
    regfree(&re);
    wchar_t wc;
    mbstate_t state = {0};
    RUN("mbrtowc", 131072, r = mbrtowc(&wc, "a", 1, &state), r == 1 && wc == L'a' && mbsinit(&state));
    if (!timed) printf("value %d %d\n", r, (int)wc);
    RUN("gmtime", 32768, tm = gmtime(&stamp), midnight(tm));
    f = tmpfile();
    assert(f);
    RUN("fputs", 32768, r = fputs("123456789012345\n", f), r >= 0);
    RUN("fprintf-int", 16384, r = fprintf(f, "%d\n", -123456), r == 8);
    RUN("fprintf-str", 16384, r = fprintf(f, "%s\n", "example"), r == 8);
    RUN("fprintf-dbl", 8192, r = fprintf(f, "%.6f\n", 3.14159265), r == 9);
    assert(!fflush(f));
    if (!timed) {
        rewind(f);
        assert(fread(out, 1, 41, f) == 41 && !memcmp(out, "123456789012345\n-123456\nexample\n3.141593\n", 41));
    }
    assert(!fclose(f));
    RUN("wcrtomb", 131072, r = wcrtomb(out, L'a', &state), r == 1 && *out == 'a');
    iconv_t cd = iconv_open("UTF-8", "ISO-8859-1");
    assert(cd != (iconv_t)-1);
    char *dst;
    size_t left, space;
    RUN("iconv", 16384, p = "caf\xe9"; left = 4; dst = out; space = sizeof out;
        r = iconv(cd, &p, &left, &dst, &space), !r && !left && dst == out+5 && !memcmp(out, "caf\xc3\xa9", 5));
    assert(!iconv_close(cd));
    assert(!setenv("SURVEY_KEY", "one", 1));
    RUN("getenv", 65536, p = getenv("SURVEY_KEY"), p && !strcmp(p, "one"));
    RUN("setenv", 32768, r = setenv("SURVEY_KEY", i%2 ? "two" : "one", 1), !r && !strcmp(getenv("SURVEY_KEY"), timed ? "two" : "one"));
    char path[4096], cwd[4096];
    assert(getcwd(cwd, sizeof cwd));
    RUN("getcwd", 8192, p = getcwd(path, sizeof path), p && !strcmp(p, cwd));
    RUN("realpath", 2048, p = realpath("files/../input", path), p && !strcmp(p+strlen(cwd), "/input"));
    RUN("dirname", 65536, strcpy(path, "files/x1"); p = dirname(path), !strcmp(p, "files"));
    RUN("opendir-close", 2048, dir = opendir("files"); r = dir ? closedir(dir) : -1, !r);
    srand(123);
    RUN("rand", 131072, r = rand(), r >= 0);
    if (!timed) printf("value %d\n", r);
    srandom(123);
    RUN("random", 131072, num = random(), num >= 0);
    if (!timed) printf("value %ld\n", num);
    RUN("crypt", 32, p = crypt("U*U*U*U*", "CC"), p && strlen(p) == 13 && !strncmp(p, "CC", 2));
    if (!timed) printf("value %s\n", p);
    pthread_mutex_t mu = PTHREAD_MUTEX_INITIALIZER;
    pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
    pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
    sem_t sem;
    assert(!sem_init(&sem, 0, 1));
    RUN("mutex", 131072, r = pthread_mutex_lock(&mu) || pthread_mutex_unlock(&mu), !r);
    RUN("cond-signal", 131072, r = pthread_cond_signal(&cond), !r);
    RUN("cond-broadcast", 131072, r = pthread_cond_broadcast(&cond), !r);
    RUN("sem", 131072, r = sem_wait(&sem) || sem_post(&sem), !r);
    RUN("rwlock-r", 131072, r = pthread_rwlock_rdlock(&rw) || pthread_rwlock_unlock(&rw), !r);
    RUN("rwlock-w", 131072, r = pthread_rwlock_wrlock(&rw) || pthread_rwlock_unlock(&rw), !r);
    assert(!sem_destroy(&sem));
    pthread_t th;
    void *ret;
    RUN("create-join", 128, r = pthread_create(&th, NULL, echo, out) || pthread_join(th, &ret), !r && ret == out);
#define MATH(fn, arg, expected) RUN(#fn, 65536, d = fn(arg), fabs(d - (expected)) < 1e-12)
    MATH(tan, .5, .5463024898437905);
    MATH(asin, .5, .523598775598299);
    MATH(acos, .5, 1.047197551196598);
    MATH(atan, .5, .463647609000806);
    MATH(sinh, .5, .521095305493747);
    MATH(cosh, .5, 1.127625965206381);
    MATH(tanh, .5, .462117157260010);
    MATH(asinh, .5, .481211825059603);
    MATH(acosh, 1.5, .962423650119207);
    MATH(atanh, .5, .549306144334055);
    MATH(exp2, .5, 1.414213562373095);
    MATH(expm1, .5, .648721270700128);
    MATH(log2, 1.5, .584962500721156);
    MATH(log10, 1.5, .176091259055681);
    MATH(log1p, .5, .405465108108164);
    MATH(sqrt, .5, .707106781186548);
    MATH(cbrt, .5, .793700525984100);
    MATH(erf, .5, .520499877813047);
    MATH(erfc, .5, .479500122186953);
    MATH(tgamma, .5, 1.772453850905516);
    MATH(lgamma, .5, .5723649429247);
    MATH(floor, .5, 0);
    MATH(ceil, .5, 1);
    MATH(round, .5, 1);
    RUN("atan2", 65536, d = atan2(.5, 1), fabs(d-.463647609000806) < 1e-12);
    RUN("hypot", 65536, d = hypot(3, 4), d == 5);
    RUN("fma", 65536, d = fma(.5, 1.5, 2), d == 2.75);
    static wchar_t wide[100002], other[100002];
    wchar_t *volatile hit;
    int sizes[] = {8, 64, 1000, 100000};
    for (int j = 0; j < 4; j++) for (int off = 0; off <= 1; off++) {
        int len = sizes[j], count = 128 + 16000000/(len+32);
        snprintf(suffix, sizeof suffix, "/%d+%d", len, off);
        char *x = a+off, *y = b+off;
        for (int i = 0; i < len; i++) y[i] = 'a';
        memset(x, 0, len);
        RUN("memset", count, p = memset(x, 'a', len), p == x && !memcmp(x, y, len));
        if (!timed) for (int i = 0; i < len; i++) assert(x[i] == 'a');
        y[len-1] = 'b';
        RUN("memcpy", count, p = memcpy(x, y, len), p == x && !memcmp(x, y, len));
        if (!timed) for (int i = 0; i < len; i++) assert(x[i] == (i == len-1 ? 'b' : 'a'));
        x[len] = y[len] = 0;
        RUN("memcmp", count, r = memcmp(x, y, len), !r);
        RUN("strlen", count, r = strlen(x), r == len);
        RUN("strcpy", count, p = strcpy(y, x), p == y && !memcmp(x,y,len+1));
        RUN("strrchr", count, result = strrchr(x, 'a'), result == x+len-2);
        RUN("memchr", count, result = memchr(x, 'b', len), result == x+len-1);
        wchar_t *w = wide+off, *z = other+off;
        for (int k = 0; k <= len; k++) w[k] = z[k] = x[k];
        RUN("wcslen", count, r = wcslen(w), r == len);
        RUN("wcscmp", count, r = wcscmp(w,z), !r);
        RUN("wcschr", count, hit = wcschr(w,L'b'), hit == w+len-1);
        RUN("wcsstr", count, hit = wcsstr(w,L"aaab"), hit == w+len-4);
        RUN("strcmp", count, r = strcmp(x, y), !r);
        RUN("strchr", count, result = strchr(x, 'b'), result == x+len-1);
        if (!timed) printf("value %td\n", result-x);
        RUN("strstr", count, result = strstr(x, "aaab"), result == x+len-4);
        if (!timed) printf("value %td\n", result-x);
    }
}

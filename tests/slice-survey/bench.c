#define _GNU_SOURCE
#include <assert.h>
#include <dirent.h>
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
        RUN("strcmp", count, r = strcmp(x, y), !r);
        RUN("strchr", count, result = strchr(x, 'b'), result == x+len-1);
        if (!timed) printf("value %td\n", result-x);
        RUN("strstr", count, result = strstr(x, "aaab"), result == x+len-4);
        if (!timed) printf("value %td\n", result-x);
    }
}

#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <fnmatch.h>
#include <glob.h>
#include <locale.h>
#include <math.h>
#include <pthread.h>
#include <search.h>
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
static int cmp(const void *a, const void *b) {
    int x = *(const int *)a, y = *(const int *)b;
    return (x > y) - (x < y);
}
static void drop(void *p) { (void)p; }
static void *echo(void *p) { return p; }
static pthread_mutex_t mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static int turn;
static void handoff(int me) {
    assert(!pthread_mutex_lock(&mu));
    while (turn != me) assert(!pthread_cond_wait(&cv, &mu));
    turn = 1 - me;
    assert(!pthread_cond_signal(&cv));
    assert(!pthread_mutex_unlock(&mu));
}
static void *peer(void *p) {
    for (int j = 0; j < *(int *)p; j++) handoff(1);
    return p;
}
#define RUN(name, count, op, check) do { \
    int n = timed ? (count) : 1; \
    uint64_t start = now(); \
    for (int i = 0; i < n; i++) { __asm__ volatile("" ::: "memory"); op; } \
    uint64_t elapsed = now() - start; \
    assert(check); \
    if (timed) printf("%s %lu %d\n", name, (unsigned long)elapsed, n); \
    else puts(name); \
} while (0)

int main(int argc, char **argv) {
    (void)argv;
    const int timed = argc > 1;
    int data[512], seed[512], key, *hit;
    char name[64], buf[8193], out[8193], *end, *line = NULL;
    size_t k, cap = 0;
    for (int j = 0; j < 512; j++) seed[j] = (j * 229) % 512;
    for (int order = 0; order < 3; order++) {
        for (int j = 0; j < 512; j++) seed[j] = order == 0 ? (j*229)%512 : order == 1 ? j : 511-j;
        snprintf(name, sizeof name, "qsort/%s512", (const char *[]) {"perm", "sorted", "reverse"}[order]);
        RUN(name, 256, memcpy(data, seed, sizeof data); qsort(data, 512, sizeof *data, cmp), data[511] == 511);
        for (int j = 0; j < 512; j++) assert(data[j] == j);
    }
    RUN("bsearch/vary-hit", 65536, key = (i * 193) % 512; hit = bsearch(&key, data, 512, sizeof *data, cmp), hit == data+key);
    RUN("bsearch/odd-miss", 65536, key = 513 + 2*(i%256); hit = bsearch(&key, data, 512, sizeof *data, cmp), !hit);
    for (int j = 0; j < 512; j++) data[j] *= 2;
    RUN("bsearch/interior-miss", 65536, key = 1 + 2*((i * 193)%511); hit = bsearch(&key, data, 512, sizeof *data, cmp), !hit);
    for (size_t j = 0; j < 6; j++) {
        size_t size = (size_t[]){8,64,256,4096,65536,262144}[j];
        snprintf(name, sizeof name, "malloc-pair/%zu", size);
        RUN(name, j < 4 ? 65536 : 2048,
            unsigned char *p = malloc(size); assert(p); p[0] = 17; p[size-1] = 31;
            __asm__ volatile("" : : "r"(p) : "memory"); assert(p[0] == 17 && p[size-1] == 31); free(p), 1);
    }
    RUN("malloc-burst/mixed64", 1024, unsigned char *p[64];
        for (int a = 0; a < 64; a++) { size_t s = 16u << (a%8); p[a] = malloc(s); assert(p[a]); p[a][s-1] = a; }
        for (int a = 0; a < 64; a++) { int q = (a*29)%64; assert(p[q][(16u << (q%8))-1] == q); free(p[q]); }, 1);
    RUN("realloc-growth/32-131072", 1024, unsigned char *p = malloc(32); assert(p); p[0] = 17; p[31] = 31;
        for (size_t s = 64; s <= 131072; s *= 2) { p = realloc(p,s); assert(p && p[0] == 17 && p[31] == 31); p[s-1] = 2; } free(p), 1);

    for (int j = 0; j < 3; j++) {
        size_t bytes = (size_t[]){16,256,8192}[j];
        memset(buf, 'y', bytes); buf[bytes-1] = '|'; buf[bytes] = 0;
        FILE *f = fmemopen(buf, bytes, "r"); assert(f);
        assert(getdelim(&line,&cap,'|',f) == (ssize_t)bytes);
        snprintf(name,sizeof name,"getdelim/reuse%zu",bytes);
        RUN(name, 8192, rewind(f); k = getdelim(&line,&cap,'|',f), k == bytes && !memcmp(line,buf,bytes+1));
        snprintf(name,sizeof name,"getdelim/grow%zu",bytes);
        RUN(name, 4096, rewind(f); { char *fresh = NULL; size_t c = 0;
            k = getdelim(&fresh,&c,'|',f); assert(k == bytes && !memcmp(fresh,buf,bytes+1)); free(fresh); }, k == bytes);
        snprintf(name,sizeof name,"fread/mem%zu",bytes);
        RUN(name, 8192, rewind(f); k = fread(out,1,bytes,f), k == bytes && !memcmp(out,buf,bytes));
        snprintf(name,sizeof name,"fgets/mem%zu",bytes);
        RUN(name, 8192, rewind(f); assert(fgets(out,sizeof out,f) == out), !memcmp(out,buf,bytes+1));
        assert(!fclose(f));
        f = fmemopen(out, sizeof out, "w"); assert(f);
        snprintf(name,sizeof name,"fwrite/mem%zu",bytes);
        RUN(name, 8192, rewind(f); k = fwrite(buf,1,bytes,f), k == bytes);
        assert(!fflush(f) && !memcmp(out,buf,bytes) && !fclose(f));
    }
    FILE *f = fopen("/dev/null", "w"); assert(f);
    RUN("fwrite/dev-null256", 32768, k = fwrite(buf, 1, 256, f), k == 256);
    assert(!fclose(f));

    assert(setlocale(LC_CTYPE, "C.UTF-8"));
    wchar_t wide[1025], converted[1025];
    for (int j = 0; j < 512; j++) { buf[j] = 'x'; wide[j] = L'x'; }
    buf[512] = 0; wide[512] = 0;
    RUN("mbstowcs/ascii512", 8192, k = mbstowcs(converted,buf,1025), k == 512 && !wmemcmp(converted,wide,513));
    RUN("wcstombs/ascii512", 8192, k = wcstombs(out,wide,sizeof out), k == 512 && !memcmp(out,buf,513));
    for (int j = 0; j < 128; j++) { memcpy(buf+6*j,"A\xc3\xa9\xe7\x8c\xab",6); wide[3*j] = L'A'; wide[3*j+1] = 0xe9; wide[3*j+2] = 0x732b; }
    buf[768] = 0; wide[384] = 0;
    RUN("mbstowcs/utf8-384", 8192, k = mbstowcs(converted,buf,1025), k == 384 && !wmemcmp(converted,wide,385));
    RUN("wcstombs/utf8-384", 8192, k = wcstombs(out,wide,sizeof out), k == 768 && !memcmp(out,buf,769));

    RUN("strtol/base0-hex", 65536, long v = strtol(" -0x123abc!",&end,0); assert(v == -0x123abc), *end == '!');
    RUN("strtoul/base36", 65536, unsigned long v = strtoul("zzzzzz!",&end,36); assert(v == 2176782335UL), *end == '!');
    RUN("strtoll/overflow", 65536, errno = 0; long long v = strtoll("9223372036854775808123!",&end,10); assert(v == INT64_MAX && errno == ERANGE), *end == '!');
    RUN("strtoull/max", 65536, unsigned long long v = strtoull("18446744073709551615!",&end,10); assert(v == UINT64_MAX), *end == '!');
    RUN("snprintf/e17", 8192, k = snprintf(out,sizeof out,"%.17e",0.125), k == 23 && !strcmp(out,"1.25000000000000000e-01"));
    RUN("snprintf/g6", 8192, k = snprintf(out,sizeof out,"%.6g",12345678.0), k == 11 && !strcmp(out,"1.23457e+07"));
    RUN("snprintf/long-double", 8192, k = snprintf(out,sizeof out,"%.18Lf",0.125L), k == 20 && !strcmp(out,"0.125000000000000000"));
    assert(!setenv("TZ","EST5EDT,M3.2.0,M11.1.0",1)); tzset();
    time_t when = 1719835200, back;
    struct tm t, local; assert(localtime_r(&when,&local));
    RUN("strftime/local", 8192, k = strftime(out,sizeof out,"%A %d %B %Y %T %z %Z",&local), k && !strcmp(out,"Monday 01 July 2024 08:00:00 -0400 EDT"));
    RUN("mktime/normalize-dst", 8192, t = local; t.tm_hour += 24; t.tm_mday--; t.tm_isdst = -1; back = mktime(&t), back == when && t.tm_isdst == 1);
    char *env[97]; char envbuf[96][24];
    for (int j = 0; j < 96; j++) { snprintf(envbuf[j],24,"SURVEY_%02d=present",j); env[j] = envbuf[j]; }
    env[96] = NULL; extern char **environ; char **saved = environ; environ = env;
    char *p;
    RUN("getenv/first96", 65536, p = getenv("SURVEY_00"), p && !strcmp(p,"present"));
    RUN("getenv/last96", 16384, p = getenv("SURVEY_95"), p && !strcmp(p,"present"));
    RUN("getenv/miss96", 16384, p = getenv("SURVEY_XX"), !p);
    environ = saved;
    memset(buf,'a',sizeof buf); memcpy(buf+4093,"aab",3);
    RUN("memmem/short-hit4096", 4096, p = memmem(buf,4096,"aaab",4), p == buf+4092);
    RUN("memmem/short-miss4096", 4096, p = memmem(buf,4096,"aaac",4), !p);
    memcpy(buf+8000,"abcdefghijklmnopqrstuvwxyz",26);
    RUN("memmem/long-hit8192", 4096, p = memmem(buf,8192,"abcdefghijklmnopqrstuvwxyz",26), p == buf+8000);
    memset(buf,'a',1024); buf[1024] = ':'; buf[1025] = 0;
    RUN("strspn/dense1024", 8192, k = strspn(buf,"abcd-_"), k == 1024);
    RUN("strcspn/dense1024", 8192, k = strcspn(buf,":,;"), k == 1024);
    RUN("strpbrk/dense1024", 8192, p = strpbrk(buf,":,;"), p == buf+1024);
    RUN("strtok/four-fields", 16384, memcpy(out,"::abc:de::fgh:jkl",18); k = 0;
        for (p = strtok(out,":"); p; p = strtok(NULL,":")) k += (unsigned char)*p; , k == 'a'+'d'+'f'+'j');
    int r;
    RUN("fnmatch/class-hit", 32768, r = fnmatch("src/*.[ch]","src/lib.c",FNM_PATHNAME), !r);
    RUN("fnmatch/star-miss", 8192, r = fnmatch("*ab*abc*abd*Q", "aabababcabdabababcabdx", 0), r == FNM_NOMATCH);
    glob_t g;
    RUN("glob/64-files", 64, assert(!glob("files/x*.c",0,NULL,&g)); k = g.gl_pathc; assert(k == 64 && !strcmp(g.gl_pathv[0],"files/x00.c") && !strcmp(g.gl_pathv[63],"files/x63.c")); globfree(&g), k == 64);

    struct hsearch_data h = {0}; char keys[128][8]; ENTRY *entry;
    assert(hcreate_r(128,&h));
    void *tree = NULL;
    for (int j = 0; j < 128; j++) {
        snprintf(keys[j],sizeof keys[j],"key%03d",j);
        assert(hsearch_r((ENTRY){keys[j],data+j},ENTER,&entry,&h));
        assert(tsearch(data+((j*73)%128), &tree, cmp));
    }
    RUN("hsearch_r/hit128", 65536, key = (i*73)%128; r = hsearch_r((ENTRY){keys[key],NULL},FIND,&entry,&h), r && entry->data == data+key);
    RUN("hsearch_r/miss128", 65536, r = hsearch_r((ENTRY){"missing",NULL},FIND,&entry,&h), !r);
    void *node;
    RUN("tfind/hit128", 65536, key = (i*73)%128; node = tfind(data+key,&tree,cmp), node && *(int **)node == data+key);
    RUN("tsearch/existing128", 65536, key = (i*73)%128; node = tsearch(data+key,&tree,cmp), node && *(int **)node == data+key);
    RUN("tsearch/insert-delete", 16384, key = 5000; assert(tsearch(&key,&tree,cmp)); assert(tdelete(&key,&tree,cmp)), !tfind(&key,&tree,cmp));
    tdestroy(tree,drop); hdestroy_r(&h);

    volatile double d;
    RUN("sin/large", 65536, d = sin(1e30), fabs(d - 0.009331468931175825) < 1e-14);
    RUN("pow/small-int", 65536, d = pow(1.25, 4.0), d == 2.44140625);
    RUN("hypot/extreme", 65536, d = hypot(1e300, 1e-20), d == 1e300);
    RUN("expf/normal", 65536, d = expf(0.25f), fabs(d - 1.2840254) < 1e-7);
    RUN("log1pf/tiny", 65536, d = log1pf(0x1p-20f), fabs(d - 0x1.fffffp-21f) < 1e-13);
    struct timespec ts;
    RUN("clock_gettime/realtime", 65536, r = clock_gettime(CLOCK_REALTIME,&ts), !r && ts.tv_sec > 1700000000 && (unsigned long)ts.tv_nsec < 1000000000);
    RUN("clock_gettime/process-cpu", 32768, r = clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&ts), !r && ts.tv_sec >= 0 && (unsigned long)ts.tv_nsec < 1000000000);
    void *ret;
    pthread_t th;
    RUN("pthread-create-join/explicit-stack", 256, pthread_attr_t attr; assert(!pthread_attr_init(&attr));
        assert(!pthread_attr_setstacksize(&attr,256*1024)); assert(!pthread_create(&th,&attr,echo,buf));
        assert(!pthread_join(th,&ret)); assert(!pthread_attr_destroy(&attr)), ret == buf);
    int rounds = timed ? 2048 : 8;
    assert(!pthread_create(&th,NULL,peer,&rounds));
    uint64_t start = now();
    for (int j = 0; j < rounds; j++) handoff(0);
    handoff(0); /* Wait for the last reply. */
    uint64_t elapsed = now()-start;
    assert(!pthread_join(th,&ret) && ret == &rounds);
    if (timed) printf("cond/ping-pong %lu %d\n",(unsigned long)elapsed,rounds);
    else puts("cond/ping-pong");
}

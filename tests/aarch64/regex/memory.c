/* Fails every allocation of regcomp and regexec in turn. Each call must report
   REG_ESPACE or its normal result, and free exactly what it allocated. */
#include <locale.h>
#include <regex.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

/* This allocator replaces the one of the library. Blocks are not reused, so
   a second free and a write after a block are noticed. */
enum { LIVE = 0x4c495645, DEAD = 0x44454144, GUARD = 32 };
struct header { size_t size; long state; };
static _Alignas(16) unsigned char arena[64 << 20];
static size_t used;
static long live, calls, fail_at = -1, faults;

void *malloc(size_t n)
{
    if (calls++ == fail_at || n > sizeof arena / 2) return 0;
    size_t room = (sizeof(struct header) + n + GUARD + 15) & ~(size_t)15;
    if (room > sizeof arena - used) return 0;
    struct header *h = (void *)(arena + used);
    used += room;
    h->size = n;
    h->state = LIVE;
    memset(h + 1, 0xa5, n + GUARD);
    live++;
    return h + 1;
}

void free(void *p)
{
    if (!p) return;
    struct header *h = (struct header *)p - 1;
    if (h->state != LIVE) { faults++; return; }
    for (int i = 0; i < GUARD; i++) if (((unsigned char *)p)[h->size + i] != 0xa5) { faults++; break; }
    h->state = DEAD;
    live--;
    memset(p, 0xdd, h->size);
}

void *calloc(size_t n, size_t size)
{
    if (size && n > SIZE_MAX / size) return 0;
    void *p = malloc(n * size);
    return p ? memset(p, 0, n * size) : 0;
}

void *realloc(void *p, size_t n)
{
    void *q = malloc(n);
    if (!q || !p) return q;
    size_t old = ((struct header *)p - 1)->size;
    memcpy(q, p, old < n ? old : n);
    free(p);
    return q;
}

static const struct { const char *pattern, *subject; int cflags; } cases[] = {
    {"a", "xa", 0}, {"", "", REG_EXTENDED}, {"(a|b)*c", "ababc", REG_EXTENDED}, {"((a)|(b(c)?))+x{2,5}", "abcaxxx", REG_EXTENDED},
    {"[^[:alpha:][:digit:]a-z-]+", "a..", REG_EXTENDED | REG_ICASE}, {"\\(a*\\)b\\1", "aabaa", 0}, {"\\(a\\|b\\)*\\1\\(c\\)\\{0,3\\}", "ababbcc", REG_ICASE},
    {"(a{0,20}b){1,20}", "aabab", REG_EXTENDED}, {"\\w+\\s\\w+", "foo bar", REG_EXTENDED | REG_NOSUB}, {"\xc3\xa9+(.)", "\xc3\xa9\xc3\xa9x", REG_EXTENDED},
    {"(((((((((((a)))))))))))", "a", REG_EXTENDED}, {"\\(a\\)\\1", "aa", REG_NOSUB},
    /* Patterns that are refused, at different stages. */
    {"(a", "", REG_EXTENDED}, {"(a|b)*[", "", REG_EXTENDED}, {"[[:none:]]", "", 0}, {"\\(a\\)\\2", "", 0}, {"a{2,1}", "", REG_EXTENDED}, {"[^[:alpha:]z-a]", "", 0},
};

static long runs, bad;

static void check(int ok, const char *what, size_t i, long at)
{
    if (ok) return;
    if (bad++ < 20) printf("case %zu, allocation %ld: %s (live %ld, faults %ld)\n", i, at, what, live, faults);
}

int main(int argc, char **argv)
{
    int velc = argc == 2 && !strcmp(argv[1], "velc");
    long after_failure = 0, after_success = 0;
    setlocale(LC_ALL, "C.UTF-8");
    for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
        regex_t re;
        regmatch_t want[6], got[6];
        for (long at = -1, wanted = 0;; at++) {
            used = 0; live = faults = calls = 0;
            memset(&re, 0x55, sizeof re);
            fail_at = at;
            int status = regcomp(&re, cases[i].pattern, cases[i].cflags);
            int hit = at < 0 || calls > at;
            fail_at = -1;
            if (at < 0) wanted = status;
            runs++;
            check(status == wanted || (at >= 0 && status == REG_ESPACE), "status of regcomp", i, at);
            if (!status) regfree(&re);
            check(!live && !faults, "blocks of regcomp", i, at);
            /* Only velc allows cleanup after failure or a second free of the same object. */
            if (velc) {
                check(!re.__opaque, "null before extra regfree", i, at);
                if (!re.__opaque) {
                    regfree(&re);
                    if (status) after_failure++;
                    else after_success++;
                    check(!re.__opaque && !live && !faults, "extra regfree", i, at);
                }
            }
            if (!hit) break;
        }
        used = 0; live = faults = 0;
        if (regcomp(&re, cases[i].pattern, cases[i].cflags)) { check(!live, "refused", i, -1); continue; }
        long kept = live;
        for (long at = -1, wanted = 0;; at++) {
            size_t mark = used;
            calls = 0;
            memset(got, 0x55, sizeof got);
            fail_at = at;
            int status = regexec(&re, cases[i].subject, 6, got, 0);
            int hit = at < 0 || calls > at;
            fail_at = -1;
            if (at < 0) { wanted = status; memcpy(want, got, sizeof got); }
            runs++;
            check(status == wanted || status == REG_ESPACE, "status of regexec", i, at);
            if (status == wanted) check(!memcmp(want, got, sizeof got), "submatches", i, at);
            check(live == kept && !faults, "blocks of regexec", i, at);
            used = mark;
            if (!hit) break;
        }
        regfree(&re);
        check(!live && !faults, "blocks of regfree", i, -1);
    }
    if (after_failure > 0 && after_success > 0) puts("extra regfree after failure and success");
    printf("%ld calls, %ld bad\n", runs, bad);
    return bad != 0;
}

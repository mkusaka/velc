/* The memory that a C caller hands over, each object right in front of a page
   that nobody may touch: the pattern, the subject, the regex_t, the matches and
   the text of an error. A byte too many ends the program with a signal. */
#define _GNU_SOURCE
#include <locale.h>
#include <regex.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static long checks, bad;
static size_t page;

static void check(int ok, const char *what, size_t size)
{
    checks++;
    if (!ok && bad++ < 20) printf("%s at %zu\n", what, size);
}

/* The end of a new page, which is filled with 0x55. */
static char *edge(void)
{
    char *p = mmap(0, 2 * page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + page, page, PROT_NONE)) _exit(2);
    memset(p, 0x55, page);
    return p + page;
}

/* The bytes from the start of the page to p are as they were. */
static int untouched(const char *end, const void *p)
{
    for (const char *q = end - page; q < (const char *)p; q++) if (*q != 0x55) return 0;
    return 1;
}

static const struct { const char *pattern, *subject; int cflags; } cases[] = {
    {"b", "ab", 0}, {"z", "abab", 0}, {"(a)|(b)|(c)", "xc", REG_EXTENDED}, {"\\(a*\\)b\\1", "xaabaa", 0},
    {"\\(a\\)\\1", "ba", 0}, {".$", "a\xc3\xa9", 0}, {"x", "a\xc3", 0}, {"\xe2\x82\xac+", "\xe2\x82\xac\xe2\x82\xac", REG_EXTENDED},
    {"[[:alpha:]]+", "  abc", REG_EXTENDED | REG_ICASE}, {"", "", 0}, {"[[:nosuchclassname:]]", "", 0}, {"[[:alpha:", "", 0},
    {"(", "", REG_EXTENDED}, {"a\\", "", 0}, {"a", "a", REG_NOSUB},
};

int main(void)
{
    page = sysconf(_SC_PAGESIZE);
    setlocale(LC_ALL, "C.UTF-8");
    char *patterns = edge(), *subjects = edge(), *objects = edge(), *matches = edge(), *texts = edge();
    regex_t *re = (regex_t *)objects - 1;
    for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
        size_t n = strlen(cases[i].pattern) + 1, m = strlen(cases[i].subject) + 1;
        if (regcomp(re, memcpy(patterns - n, cases[i].pattern, n), cases[i].cflags)) continue;
        for (size_t count = 0; count < 12; count++) {
            regmatch_t *match = (regmatch_t *)matches - count;
            memset(matches - page, 0x55, page);
            int status = regexec(re, memcpy(subjects - m, cases[i].subject, m), count, match, 0);
            check(untouched(matches, match), "a match before the array", count);
            if (status || cases[i].cflags & REG_NOSUB) continue;
            for (size_t k = 0; k < count; k++)
                check(match[k].rm_so >= -1 && match[k].rm_eo <= (regoff_t)m - 1, "no match stored", k);
        }
        regfree(re);
        check(untouched(objects, re), "a store before the regex_t", i);
    }
    for (int code = -1; code < 16; code++) {
        char whole[128];
        size_t need = regerror(code, 0, whole, sizeof whole);
        check(need == strlen(whole) + 1, "length of a message", code);
        check(regerror(code, 0, 0, 0) == need, "length without a buffer", code);
        for (size_t n = 1; n < need + 3; n++) {
            char *text = texts - n;
            memset(texts - page, 0x55, page);
            check(regerror(code, 0, text, n) == need, "length of a cut message", n);
            size_t kept = n < need ? n - 1 : need - 1;
            check(!memcmp(text, whole, kept) && !text[kept], "text of a cut message", n);
            check(untouched(texts, text), "a byte before the text", n);
        }
    }
    printf("%ld checks, %ld bad\n", checks, bad);
    return bad != 0;
}

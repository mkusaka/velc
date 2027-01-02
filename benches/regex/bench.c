/* Timing driver for the paired runner in ../stdio-calls/run.py. */
#define _POSIX_C_SOURCE 200809L
#include <locale.h>
#include <pthread.h>
#include <regex.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const struct {
    const char *name, *pattern, *text;
    int flags, matched;
} cases[] = {
    {"no-tags", "ab", "zabx", REG_EXTENDED | REG_NOSUB, 1},
    {"tags", "^(a|ab)(b?)$", "ab", REG_EXTENDED, 1},
    {"nested", "^((ab|a)+)(b?)$", "aba", REG_EXTENDED, 1},
    {"repeated-tags", "^(a*)(a*)$", "aaaaaaaaaaaaaaaa", REG_EXTENDED, 1},
    {"backref", "^\\(ab\\)\\1$", "abab", 0, 1},
    {"backref-miss", "^\\(ab\\)\\1$", "abac", 0, 0},
    {"utf8-class", "^([[:alpha:]]+)([[:digit:]]+)$", "éé12", REG_EXTENDED, 1},
};

static void *sleeper(void *unused)
{
    (void)unused;
    for (;;) pause();
}

int main(int argc, char **argv)
{
    size_t c = 0, count = sizeof cases / sizeof *cases;
    if (argc == 1) {
        for (; c < count; c++) printf("%s\ncompile/%s\n", cases[c].name, cases[c].name);
        return 0;
    }
    if (argc != 5 || !setlocale(LC_CTYPE, "C.UTF-8")) return 2;
    int compile = strncmp(argv[1], "compile/", 8) == 0;
    const char *name = argv[1] + (compile ? 8 : 0);
    while (c < count && strcmp(cases[c].name, name)) c++;
    if (c == count) return 2;
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    regex_t re;
    if (regcomp(&re, cases[c].pattern, cases[c].flags)) return 2;
    regmatch_t tags[6];
    size_t ntags = cases[c].flags & REG_NOSUB ? 0 : sizeof tags / sizeof *tags;
    int expected = cases[c].matched ? 0 : REG_NOMATCH;
    if (regexec(&re, cases[c].text, ntags, tags, 0) != expected) return 3;
    while (samples--) {
        struct timespec a, b;
        long wrong = 0;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        if (compile) {
            for (long i = 0; i < n; i++) {
                regex_t item;
                if (regcomp(&item, cases[c].pattern, cases[c].flags)) return 3;
                regfree(&item);
            }
        } else {
            for (long i = 0; i < n; i++) wrong += regexec(&re, cases[c].text, ntags, tags, 0) != expected;
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b)) return 2;
        if (wrong || (ntags && cases[c].matched &&
            (tags[0].rm_so != 0 || tags[0].rm_eo != (regoff_t)strlen(cases[c].text)))) return 3;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    regfree(&re);
    return 0;
}

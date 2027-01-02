/* Timing driver for the paired runner in ../stdio-calls/run.py. */
#define _POSIX_C_SOURCE 200809L
#include <locale.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define LONG_NAME "12345678901234567890123"
#define MIXED "C.UTF-8;C;" LONG_NAME ";C;C;C"
static const struct {
    const char *name, *input, *expected;
    int category;
} cases[] = {
    {"all-c", "C", "C", LC_ALL},
    {"named", LONG_NAME, LONG_NAME, LC_TIME},
    {"all-mixed", MIXED, MIXED, LC_ALL},
    {"query-mixed", NULL, MIXED, LC_ALL},
};

static void *sleeper(void *unused)
{
    (void)unused;
    for (;;) pause();
}

int main(int argc, char **argv)
{
    size_t i = 0, count = sizeof cases / sizeof *cases;
    if (argc == 1) {
        for (; i < count; i++) puts(cases[i].name);
        return 0;
    }
    if (argc != 5) return 2;
    while (i < count && strcmp(cases[i].name, argv[1])) i++;
    if (i == count) return 2;
    if (!setlocale(cases[i].category, cases[i].input ? cases[i].input : MIXED)) return 2;
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    while (samples--) {
        struct timespec a, b;
        long wrong = 0;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        for (long j = 0; j < n; j++) {
            const char *result = setlocale(cases[i].category, cases[i].input);
            wrong += !result || strcmp(result, cases[i].expected) != 0;
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b) || wrong) return 3;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    return 0;
}

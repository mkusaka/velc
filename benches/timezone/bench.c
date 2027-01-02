/* Timing driver for the paired runner in ../stdio-calls/run.py. */
#define _POSIX_C_SOURCE 200809L
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const struct {
    const char *name, *zone;
    time_t base;
    int inverse;
} cases[] = {
    {"utc", "UTC0", 1710053996, 0},
    {"monthly", "EST5EDT,M3.2.0/2,M11.1.0/2", 1710053996, 0},
    {"ordinal", "STD0DST-1,J60/0,J300/23", 1709251196, 0},
    {"before-epoch", "STD0DST-1,M2.5.0/0,M3.1.0/0", -2203891204LL, 0},
    {"tzif", "America/New_York", 1710053996, 0},
    {"inverse", "EST5EDT,M3.2.0/2,M11.1.0/2", 0, 1},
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
        for (; c < count; c++) puts(cases[c].name);
        return 0;
    }
    if (argc != 5) return 2;
    while (c < count && strcmp(cases[c].name, argv[1])) c++;
    if (c == count || setenv("TZ", cases[c].zone, 1)) return 2;
    tzset();
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    while (samples--) {
        struct timespec a, b;
        long wrong = 0;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        if (cases[c].inverse) {
            for (long i = 0; i < n; i++) {
                struct tm t = {.tm_year=124, .tm_mon=2, .tm_mday=10, .tm_hour=1,
                               .tm_min=59, .tm_sec=56 + (int)(i & 7), .tm_isdst=-1};
                wrong += mktime(&t) == (time_t)-1;
            }
        } else {
            for (long i = 0; i < n; i++) {
                time_t t = cases[c].base + (i & 7);
                struct tm out;
                wrong += localtime_r(&t, &out) != &out;
            }
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b) || wrong) return 3;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    return 0;
}

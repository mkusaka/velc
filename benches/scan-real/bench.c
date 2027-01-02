/* Paired floating-input timing driver for ../stdio-calls/run.py. */
#define _POSIX_C_SOURCE 200809L
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

static const struct {
    const char *name, *input;
    enum { STR, FILE80, WIDE, NARROW, TEXT } kind;
} cases[] = {
    {"sscanf/short", "123456", STR},
    {"sscanf/compact", "-123.375e-12", STR},
    {"sscanf/fallback", "1.23456789012345678901234567e-203", STR},
    {"sscanf/hex", "0x1.2345p+17", STR},
    {"sscanf/special", "nan", STR},
    {"fscanf/compact", "-123.375e-12", FILE80},
    {"fscanf/fallback", "1.23456789012345678901234567e-203", FILE80},
    {"swscanf/fallback", "1.23456789012345678901234567e-203", WIDE},
    {"sscanf/narrow", "1.2345678901234567e-203", NARROW},
    {"strtold/fallback", "1.23456789012345678901234567e-203", TEXT},
    {"strtold/short", "123456", TEXT},
    {"strtold/compact", "-123.375e-12", TEXT},
    {"strtold/binade", "8192e-27", TEXT},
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
    if (c == count) return 2;
    const char *input = cases[c].input;
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    FILE *file = NULL;
    static char buffer[65536];
    wchar_t wide[64];
    size_t len = strlen(input);
    if (cases[c].kind == FILE80) {
        size_t used = 0;
        while (used + len + 1 <= sizeof buffer) {
            memcpy(buffer + used, input, len);
            used += len;
            buffer[used++] = ' ';
        }
        file = fmemopen(buffer, used, "r");
        if (!file) return 2;
    } else if (cases[c].kind == WIDE) {
        if (len >= sizeof wide / sizeof *wide) return 2;
        for (size_t i = 0; i <= len; i++) wide[i] = (unsigned char)input[i];
    }
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    while (samples--) {
        struct timespec a, b;
        long wrong = 0;
        long double x;
        double y;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        switch (cases[c].kind) {
        case STR: for (long i = 0; i < n; i++) wrong += sscanf(input, "%Lf", &x) != 1; break;
        case FILE80:
            for (long i = 0; i < n; i++) {
                int got = fscanf(file, "%Lf", &x);
                if (got == EOF && feof(file)) {
                    rewind(file);
                    got = fscanf(file, "%Lf", &x);
                }
                wrong += got != 1;
            }
            break;
        case WIDE: for (long i = 0; i < n; i++) wrong += swscanf(wide, L"%Lf", &x) != 1; break;
        case NARROW: for (long i = 0; i < n; i++) wrong += sscanf(input, "%lf", &y) != 1; break;
        case TEXT: for (long i = 0; i < n; i++) {
            char *end;
            x = strtold(input, &end);
            wrong += end != input + len || x == 0;
        } break;
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b) || wrong) return 3;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    if (file && fclose(file)) return 2;
    return 0;
}

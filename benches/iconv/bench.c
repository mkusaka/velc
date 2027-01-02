/* Timing driver for the paired runner in ../stdio-calls/run.py. */
#define _POSIX_C_SOURCE 200809L
#include <iconv.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const struct {
    const char *name, *to, *from, *input;
    size_t in, out, replaced;
} cases[] = {
#define CASE(name, to, from, input, out, replaced) {name, to, from, input, sizeof(input)-1, out, replaced}
    CASE("ascii", "UTF-8", "CP1252", "Header: abcdefgh", 16, 0),
    CASE("mixed", "UTF-8", "CP1252", "abc A\x80" "de\xe9" "x", 13, 0),
    CASE("dense", "UTF-8", "CP1252", "\xe9\xe9\xe9\xe9\xe9\xe9\xe9\xe9", 16, 0),
    CASE("reverse", "CP1252", "UTF-8", "abc A\xe2\x82\xac" "de\xc3\xa9" "x", 10, 0),
    CASE("replacement", "IBM1047", "UTF-8", "A\xf0\x9f\x98\x80" "BCD", 5, 1),
    CASE("ibm1047", "UTF-8", "IBM1047", "\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8", 8, 0),
    CASE("utf16-control", "UTF-16LE", "UTF-8", "Header: abcdefgh", 32, 0),
    {"open-first", "UTF-8", "char", NULL, 0, 0, 0},
    {"open-legacy", "UTF-8", "WiNdOwS_1252", NULL, 0, 0, 0},
    {"open-last", "UTF-8", "CP-1047", NULL, 0, 0, 0},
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
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    iconv_t cd = (iconv_t)-1;
    if (cases[c].input) {
        cd = iconv_open(cases[c].to, cases[c].from);
        if (cd == (iconv_t)-1) return 2;
    }
    while (samples--) {
        struct timespec a, b;
        long wrong = 0;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        if (cases[c].input) {
            for (long i = 0; i < n; i++) {
                char buffer[64], *out = buffer, *in = (char *)cases[c].input;
                size_t left = cases[c].in, room = sizeof buffer;
                size_t r = iconv(cd, &in, &left, &out, &room);
                wrong += r != cases[c].replaced || left != 0 || sizeof buffer - room != cases[c].out;
            }
        } else {
            for (long i = 0; i < n; i++) {
                iconv_t descriptor = iconv_open(cases[c].to, cases[c].from);
                if (descriptor == (iconv_t)-1 || iconv_close(descriptor)) return 3;
            }
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b) || wrong) return 3;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    return cases[c].input && iconv_close(cd) != 0;
}

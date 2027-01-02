#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <wchar.h>

static wchar_t words[4097];
static wchar_t *(*volatile search)(const wchar_t *, wchar_t);

static uint64_t ns(void)
{
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + (uint64_t)t.tv_nsec;
}

int main(int argc, char **argv)
{
    if (argc != 4) return 1;
    size_t n = strtoul(argv[1], NULL, 10), pos = strtoul(argv[2], NULL, 10);
    unsigned reverse = (unsigned)strtoul(argv[3], NULL, 10);
    if (n > 4096) return 2;
    for (size_t i = 0; i < n; ++i) words[i] = L'a';
    words[n] = 0;
    if (pos < n) words[pos] = L'b';
    search = reverse ? wcsrchr : wcschr;
    const size_t q = pos < n && !reverse ? pos + 1 : n + 1;
    const size_t calls = 32000000 / (q + 8);
    size_t hits = 0;
    uint64_t start = ns();
    for (size_t i = 0; i < calls; ++i) hits += search(words, L'b') != NULL;
    uint64_t elapsed = ns() - start;
    if (hits != (pos < n ? calls : 0)) return 3;
    printf("%" PRIu64 "\n", elapsed);
    return 0;
}

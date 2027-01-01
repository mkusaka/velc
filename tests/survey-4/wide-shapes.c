#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <inttypes.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

static wchar_t hay[100001], needle[2049];
static const size_t middle_widths[] = {2, 3, 4, 5, 6, 8, 32, 256, 2048};
static wchar_t *(*volatile search)(const wchar_t *, const wchar_t *) = wcsstr;
static const char *const shapes[] = {"a..ab", "ab..b", "abab..c", "distinct", "natural"};
static const size_t widths[] = {2, 3, 4, 5, 6, 8, 12, 16};
static const char *const words[] = {"ox", "owl", "wind", "beech", "forest", "mountain", "thunderstorm", "counterclockwise"};
static const char text[] = "light slipped across the water as the tide rose. a small boat turned near the harbor, and the waves ran up the shore. gulls drifted above the quiet sea. ";

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t));
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static wchar_t *oracle(size_t n, size_t m)
{
    for (size_t i = 0; i + m <= n; ++i) {
        size_t j = 0;
        while (j < m && hay[i+j] == needle[j]) ++j;
        if (j == m) return hay+i;
    }
    return NULL;
}

static void prepare(size_t n, size_t w, size_t kind, int hit)
{
    size_t m = widths[w];
    for (size_t j = 0; j < m; ++j) {
        switch (kind) {
        case 0: needle[j] = j == m-1 ? L'b' : L'a'; break;
        case 1: needle[j] = j == 0 ? L'a' : L'b'; break;
        case 2: needle[j] = j == m-1 ? L'c' : L'a' + j%2; break;
        case 3: needle[j] = L'a' + j; break;
        default: needle[j] = words[w][j]; break;
        }
    }
    if (kind == 4) assert(strlen(words[w]) == m);
    for (size_t j = 0; j < n; ++j) {
        switch (kind) {
        case 0: hay[j] = L'a'; break;
        case 1: hay[j] = j%m == 0 ? L'a' : j%m == m-1 ? L'x' : L'b'; break;
        case 2: hay[j] = L'a' + j%2; break;
        case 3: hay[j] = j%37 < m-1 ? L'a' + j%37 : L'Z'; break;
        default: hay[j] = text[j%(sizeof text-1)]; break;
        }
    }
    if (hit) for (size_t j = 0; j < m; ++j) hay[n-m+j] = needle[j];
    hay[n] = needle[m] = 0;
    assert(oracle(n,m) == (hit ? hay+n-m : NULL));
}

int main(int argc, char **argv)
{
    int timed = argc == 2 && !strcmp(argv[1], "time");
    for (size_t n = 1000; n <= 100000; n *= 100)
        for (size_t w = 0; w < sizeof widths/sizeof *widths; ++w)
            for (size_t kind = 0; kind < sizeof shapes/sizeof *shapes; ++kind)
                for (int hit = 0; hit != 2; ++hit) {
                    prepare(n,w,kind,hit);
                    const wchar_t *want = hit ? hay+n-widths[w] : NULL;
                    assert(search(hay,needle) == want);
                    printf("%zu/%zu/%s/%s", n, widths[w], shapes[kind], hit ? "late" : "absent");
                    if (timed) {
                        unsigned reps = n == 1000 ? 1024 : 16;
                        uint64_t before = stamp();
                        for (unsigned r = 0; r < reps; ++r) assert(search(hay,needle) == want);
                        printf(" %" PRIu64 " %u", stamp()-before, reps);
                    }
                    putchar('\n');
                }
    const size_t n=100000;
    for (size_t w=0; w<sizeof middle_widths/sizeof *middle_widths; ++w) {
        const size_t m=middle_widths[w];
        for (int hit=0; hit!=2; ++hit) {
            for (size_t j=0; j<n; ++j) hay[j]=L'a';
            for (size_t j=0; j<m; ++j) needle[j]=L'a';
            needle[m/2]=L'b';
            if (hit) hay[n-m+m/2]=L'b';
            hay[n]=needle[m]=0;
            const wchar_t *want=hit ? hay+n-m : NULL;
            assert(search(hay,needle)==want);
            printf("%zu/%zu/middle-b/%s",n,m,hit ? "late" : "absent");
            if (timed) {
                const unsigned reps=m>=256 ? 1 : m>=32 ? 4 : 16;
                const uint64_t before=stamp();
                for (unsigned r=0; r<reps; ++r) assert(search(hay,needle)==want);
                printf(" %" PRIu64 " %u",stamp()-before,reps);
            }
            putchar('\n');
        }
    }
}

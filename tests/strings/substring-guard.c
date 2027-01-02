#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static unsigned byte(unsigned char c, int fold)
{
    return fold && c >= 'A' && c <= 'Z' ? c + ('a' - 'A') : c;
}

static char *first(char *h, size_t n, const char *p, size_t m, int fold)
{
    if (m > n) return NULL;
    for (size_t i = 0; i <= n - m; i++) {
        size_t j = 0;
        while (j < m && byte(h[i + j], fold) == byte(p[j], fold)) j++;
        if (j == m) return h + i;
    }
    return NULL;
}

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page < 128) return 1;
    char *p = mmap(NULL, (size_t)page * 5, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + page, (size_t)page, PROT_READ | PROT_WRITE) ||
        mprotect(p + 3 * page, (size_t)page, PROT_READ | PROT_WRITE)) return 2;
    unsigned long cases = 0;
    for (size_t n = 0; n <= 72; n++) {
        for (size_t m = 0; m <= 24; m++) {
            for (unsigned mode = 0; mode < 8; mode++) {
                char *h = mode & 1 ? p + 2 * page - n - 1 : p + page;
                char *w = mode & 2 ? p + 4 * page - m - 1 : p + 3 * page;
                for (size_t i = 0; i < n; i++) h[i] = (char)('a' + i % (1 + mode % 4));
                for (size_t i = 0; i < m; i++) w[i] = (char)('a' + (m + i) % (1 + mode % 4));
                if ((mode & 4) && m <= n) memcpy(h + (n - m) / 2, w, m);
                h[n] = w[m] = 0;
                if (strstr(h, w) != first(h, n, w, m, 0)) return 3;
                for (size_t i = 0; i < m; i += 2) w[i] -= 'a' - 'A';
                if (strcasestr(h, w) != first(h, n, w, m, 1)) return 4;
                if (n) h[n / 2] = 0;
                if (m) w[m / 2] = 0;
                if (memmem(h, n + 1, w, m + 1) != first(h, n + 1, w, m + 1, 0) ||
                    memmem(h, n, w, m) != first(h, n, w, m, 0)) return 5;
                cases += 4;
            }
        }
    }
    char *h = p + 2 * page - 9;
    memcpy(h, "abCDABcd", 9);
    if (strstr(h, h + 4) != h + 4 || strcasestr(h, h + 4) != h ||
        memmem(h, 8, h + 4, 4) != h + 4) return 6;
    void *(*volatile binary)(const void *, size_t, const void *, size_t) = memmem;
    if (binary(h, 8, NULL, 0) != h || binary(NULL, 0, p, 1) != NULL) return 7;
    printf("substring searches: %lu guarded first-match cases\n", cases + 5);
    return 0;
}

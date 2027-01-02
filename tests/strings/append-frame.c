#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static size_t min(size_t a, size_t b) { return a < b ? a : b; }

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page < 256) return 1;
    char *map = mmap(0, (size_t)page * 2, PROT_READ | PROT_WRITE,
                     MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (map == MAP_FAILED || mprotect(map + page, (size_t)page, PROT_NONE)) return 2;
    char data[112], want[112];
    unsigned long cases = 0;
    for (size_t len = 0; len <= 33; len++) {
        char *src = map + page - len - 1;
        for (size_t i = 0; i < len; i++) src[i] = (char)('a' + i % 26);
        src[len] = 0;
        for (size_t off = 1; off <= 16; off++) {
            char *d = data + off;
            char *w = want + off;
            memset(data, '@', sizeof data);
            memset(want, '@', sizeof want);
            memcpy(w, src, len + 1);
            if (strcpy(d, src) != d || memcmp(data, want, sizeof data)) return 3;
            memset(data, '@', sizeof data);
            if (stpcpy(d, src) != d + len || memcmp(data, want, sizeof data)) return 4;
            memset(data, '@', sizeof data);
            memset(want, '@', sizeof want);
            memset(d, 'X', off);
            memset(w, 'X', off);
            d[off] = 0;
            memcpy(w + off, src, len + 1);
            if (strcat(d, src) != d || memcmp(data, want, sizeof data)) return 5;
            cases += 3;
            for (size_t n = 0; n <= 35; n++) {
                size_t take = min(n, len);
                char *bounded = n && n <= len ? src + len + 1 - n : src;
                if (n && n <= len) bounded[n - 1] = 'z';
                memset(data, '@', sizeof data);
                memset(want, '@', sizeof want);
                memset(d, 'X', off);
                memset(w, 'X', off);
                d[off] = 0;
                if (take) memcpy(w + off, bounded, take);
                w[off + take] = 0;
                if (strncat(d, bounded, n) != d || memcmp(data, want, sizeof data)) return 6;
                src[len] = 0;
                memset(data, '@', sizeof data);
                memset(want, '@', sizeof want);
                if (n) {
                    take = min(n - 1, len);
                    memcpy(w, src, take);
                    w[take] = 0;
                }
                if (strlcpy(d, src, n) != len || memcmp(data, want, sizeof data)) return 7;
                memset(data, '@', sizeof data);
                memset(want, '@', sizeof want);
                memset(d, 'X', off);
                memset(w, 'X', off);
                d[off] = w[off] = 0;
                if (off < n) {
                    take = min(n - off - 1, len);
                    memcpy(w + off, src, take);
                    w[off + take] = 0;
                }
                if (strlcat(d, src, n) != min(off, n) + len || memcmp(data, want, sizeof data)) return 8;
                cases += 3;
            }
        }
    }
    static const char readonly[] = "abc";
    char shared[] = "abc";
    if (strlcat((char *)readonly, "X", 2) != 3) return 9;
    if (strlcat(shared + 1, shared, 2) != 5 || memcmp(shared, "abc", sizeof shared)) return 10;
    if (strlcat(NULL, shared, 0) != 3 || memcmp(shared, "abc", sizeof shared)) return 11;
    volatile size_t max = SIZE_MAX;
    char *tight = map + page - 3;
    if (strlcpy(tight + 1, "X", max) != 1 || memcmp(tight + 1, "X", 2)) return 12;
    memcpy(tight, "D", 2);
    if (strncat(tight, "X", max) != tight || memcmp(tight, "DX", 3)) return 13;
    memcpy(tight, "D", 2);
    if (strlcat(tight, "X", max) != 2 || memcmp(tight, "DX", 3)) return 14;
    cases += 6;
    printf("string copy and append: %lu exact frames and results\n", cases);
    return 0;
}

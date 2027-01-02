#define _GNU_SOURCE
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 64) return 2;
    unsigned char *map = mmap(NULL, 3 * (size_t)page, PROT_NONE,
                              MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (map == MAP_FAILED || mprotect(map + page, (size_t)page, PROT_READ | PROT_WRITE)) return 2;
    unsigned checks = 0;
    for (size_t n = 0; n <= 64; n++) {
        for (int right = 0; right <= 1; right++) {
            unsigned char *p = right ? map + 2 * page - n - 1 : map + page;
            for (size_t i = 0; i < n; i++) p[i] = (unsigned char)(129 + (i * 37 + n) % 127);
            p[n] = 0;
            const char *s = (const char *)p;
            for (int c = -256; c < 256; c++) {
                const char *first = NULL, *last = NULL;
                for (size_t i = 0; i <= n; i++) {
                    if (p[i] == (unsigned char)c) {
                        if (!first) first = s + i;
                        last = s + i;
                    }
                }
                if (strchr(s, c) != first || index(s, c) != first ||
                    strchrnul(s, c) != (first ? first : s + n) ||
                    strrchr(s, c) != last || rindex(s, c) != last) return 1;
                if (memchr(s, c, n + 1) != first || memrchr(s, c, n + 1) != last ||
                    memrchr(s, c, 0) || (first && memchr(s, c, (size_t)page) != first)) return 6;
                char set[] = { (char)c, 0 };
                if (n && set[0] && (c & 1)) {
                    char pair[] = { set[0], s[0], 0 };
                    size_t a = 0, r = 0;
                    while (a < n && (s[a] == pair[0] || s[a] == pair[1])) a++;
                    while (r < n && s[r] != pair[0] && s[r] != pair[1]) r++;
                    if (strspn(s, pair) != a || strcspn(s, pair) != r ||
                        strpbrk(s, pair) != (r < n ? s + r : NULL)) return 3;
                } else {
                    size_t a = 0;
                    while (a < n && set[0] && s[a] == set[0]) a++;
                    const char *hit = set[0] ? first : NULL;
                    if (strspn(s, set) != a || strcspn(s, set) != (size_t)((hit ? hit : s + n) - s) ||
                        strpbrk(s, set) != hit) return 4;
                }
                checks++;
            }
        }
    }
    char *s = (char *)(map + 2 * page - 4);
    memcpy(s, "abc", 4);
    locale_t loc = newlocale(LC_ALL_MASK, "C", 0);
    if (!loc) return 2;
    volatile size_t max = SIZE_MAX;
    void *(*volatile forward)(const void *, int, size_t) = memchr;
    void *(*volatile reverse)(const void *, int, size_t) = memrchr;
    if (forward(NULL, 'a', 0) || reverse(NULL, 'a', 0) || forward(s, 'a', max) != s) return 7;
    if (strspn(s, s + 1) != 0 || strcspn(s, s + 1) != 1 || strpbrk(s, s + 1) != s + 1 ||
        strcmp(s, s + 1) >= 0 || strncmp(s, s + 1, max) >= 0 ||
        strcoll(s, s + 1) >= 0 || strcoll_l(s, s + 1, loc) >= 0 || strverscmp(s, s + 1) >= 0) return 5;
    freelocale(loc);
    if (munmap(map, 3 * (size_t)page)) return 2;
    printf("guarded zero/key searches: %u cases and overlapping byte views\n", checks);
    return 0;
}

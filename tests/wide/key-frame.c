#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0 || (size_t)page < 33 * sizeof(wchar_t)) return 1;
    char *area = mmap(NULL, 3 * (size_t)page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (area == MAP_FAILED || mprotect(area + page, (size_t)page, PROT_READ | PROT_WRITE)) return 2;
    const wchar_t keys[] = {L'a', L'b', (wchar_t)UINT32_C(0x80000000), (wchar_t)UINT32_MAX, L'z', 0};
    for (unsigned side = 0; side < 2; ++side) {
        for (size_t n = 0; n <= 32; ++n) {
            wchar_t *s = side ? (wchar_t *)(area + 2 * page) - n - 1 : (wchar_t *)(area + page);
            for (unsigned pattern = 0; pattern < 3; ++pattern) {
                for (size_t j = 0; j < n; ++j)
                    s[j] = keys[(j * pattern + n) % 4];
                s[n] = 0;
                for (size_t k = 0; k < sizeof(keys) / sizeof(*keys); ++k) {
                    wchar_t *first = NULL, *last = NULL;
                    for (size_t j = 0; j <= n; ++j) {
                        if (s[j] != keys[k]) continue;
                        if (!first) first = s + j;
                        last = s + j;
                    }
                    if (wcschr(s, keys[k]) != first || wcsrchr(s, keys[k]) != last) return 3;
                }
            }
        }
    }
    if (munmap(area, 3 * (size_t)page)) return 4;
    puts("PASS wcschr and wcsrchr: 1188 guarded first/last searches");
    return 0;
}

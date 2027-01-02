#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

int main(void)
{
    const size_t lengths[] = {0, 1, 3, 4, 15, 16, 33, 129};
    const uint32_t values[] = {0, 0x80808080, 0xffffffff, 0x01, 0x810002a7};
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 1024 || raw % sizeof(wchar_t)) return 1;
    size_t page = (size_t)raw, words = page / sizeof(wchar_t);
    char *p = mmap(0, 3 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return 2;
    wchar_t *d = (wchar_t *)(p + page);
    if (mprotect(d, page, PROT_READ | PROT_WRITE)) return 3;
    wchar_t fresh[33];
    if (wmemset(fresh, (wchar_t)0x810002a7, 33) != fresh) return 4;
    for (size_t i = 0; i < 33; ++i) if ((uint32_t)fresh[i] != UINT32_C(0x810002a7)) return 5;
    for (size_t k = 0; k < sizeof lengths / sizeof *lengths; ++k) {
        size_t n = lengths[k];
        for (size_t j = 0; j < sizeof values / sizeof *values; ++j) {
            for (size_t edge = 0; edge <= 1; ++edge) {
                size_t at = edge ? words - n : 0;
                for (size_t i = 0; i < words; ++i) d[i] = 42;
                errno = EBUSY;
                if (wmemset(d + at, (wchar_t)values[j], n) != d + at || errno != EBUSY) return 6;
                for (size_t i = 0; i < words; ++i) {
                    uint32_t expected = at <= i && i < at + n ? values[j] : 42;
                    if ((uint32_t)d[i] != expected) return 7;
                }
            }
        }
    }
    if (munmap(p, 3 * page)) return 8;
    puts("PASS wmemset: repeated and nonuniform words, exact frame and returned destination");
    return 0;
}

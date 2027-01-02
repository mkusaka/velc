#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

static wchar_t word(size_t i)
{
    return (wchar_t)(UINT32_C(0x810002a7) + (uint32_t)i * UINT32_C(0x01010101));
}

int main(void)
{
    static const size_t lengths[] = {0, 1, 2, 7, 31, 64, 129};
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 1024 || raw % sizeof(wchar_t)) return 1;
    size_t page = (size_t)raw, words = page / sizeof(wchar_t);
    unsigned char *p = mmap(0, 5 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return 2;
    wchar_t *s = (wchar_t *)(p + page), *d = (wchar_t *)(p + 3 * page);
    if (mprotect(s, page, PROT_READ | PROT_WRITE) ||
        mprotect(d, page, PROT_READ | PROT_WRITE)) return 3;
    for (size_t i = 0; i < words; ++i) s[i] = word(i);
    if (mprotect(s, page, PROT_READ)) return 4;
    wchar_t fresh[7];
    if (wmemcpy(fresh, s, 7) != fresh) return 5;
    for (size_t i = 0; i < 7; ++i) if (fresh[i] != word(i)) return 6;
    errno = EBUSY;
    for (size_t k = 0; k < sizeof lengths / sizeof *lengths; ++k) {
        size_t n = lengths[k], end = words - n;
        for (size_t i = 0; i < words; ++i) d[i] = word(i + 101);
        if (wmemcpy(d + end, s, n) != d + end) return 7;
        for (size_t i = 0; i < words; ++i)
            if (d[i] != word(i < end ? i + 101 : i - end)) return 8;
        for (int direction = -1; direction <= 1; ++direction) {
            size_t edge = direction > 0 ? end - 1 : 0;
            size_t from = edge + (direction < 0), to = edge + (direction > 0);
            for (size_t i = 0; i < words; ++i) d[i] = word(i);
            if (wmemmove(d + to, d + from, n) != d + to) return 9;
            for (size_t i = 0; i < words; ++i)
                if (d[i] != word(to <= i && i < to + n ? from + i - to : i)) return 10;
        }
    }
    if (errno != EBUSY || munmap(p, 5 * page)) return 11;
    puts("PASS wmemcpy and wmemmove: exact word count, overlap and returned destination");
    return 0;
}

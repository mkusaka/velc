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
    const size_t lengths[] = {0, 1, 3, 4, 5, 16, 129};
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 1024 || raw % sizeof(wchar_t)) return 1;
    size_t page = (size_t)raw, words = page / sizeof(wchar_t);
    char *p = mmap(0, 5 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return 2;
    wchar_t *s = (wchar_t *)(p + page), *d = (wchar_t *)(p + 3 * page);
    if (mprotect(d, page, PROT_READ | PROT_WRITE)) return 3;
    for (size_t k = 0; k < sizeof lengths / sizeof *lengths; ++k) {
        size_t len = lengths[k];
        wchar_t *src = s + words - len - 1;
        if (mprotect(s, page, PROT_READ | PROT_WRITE)) return 4;
        for (size_t i = 0; i < len; ++i) src[i] = word(i);
        src[len] = 0;
        if (mprotect(s, page, PROT_READ)) return 5;
        for (size_t mode = 0; mode < 4; ++mode) {
            size_t n = len + (mode >= 2 ? 3 : 1);
            wchar_t *dst = d + words - n;
            for (size_t i = 0; i < words; ++i) d[i] = word(200);
            errno = EBUSY;
            wchar_t *r = mode == 0 ? wcscpy(dst, src) : mode == 1 ? wcpcpy(dst, src)
                : mode == 2 ? wcsncpy(dst, src, n) : wcpncpy(dst, src, n);
            if (r != dst + (mode % 2 ? len : 0) || errno != EBUSY) return 6;
            for (size_t i = 0; i < words; ++i) {
                size_t at = words - n;
                wchar_t expected = i < at ? word(200) : i - at < len ? word(i - at) : 0;
                if (d[i] != expected) return 7;
            }
        }
        if (mprotect(s, page, PROT_READ | PROT_WRITE)) return 8;
        src++;
        for (size_t i = 0; i < len; ++i) src[i] = word(i);
        if (mprotect(s, page, PROT_READ)) return 9;
        wchar_t *dst = d + words - len;
        if (wcsncpy(dst, src, len) != dst || wcpncpy(dst, src, len) != dst + len) return 10;
        for (size_t i = 0; i < len; ++i) if (dst[i] != word(i)) return 11;
    }
    if (munmap(p, 5 * page)) return 12;
    puts("PASS wide string copies: guarded source bounds, padding, destination frame and end pointers");
    return 0;
}

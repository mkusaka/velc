#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 1024) return 1;
    size_t page = (size_t)raw;
    unsigned char *p = mmap(0, page * 3, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + page, page, PROT_READ | PROT_WRITE)) return 2;
    unsigned char *const lo = p + page;
    unsigned char *const hi = lo + page;
    const size_t sizes[] = {0, 1, 7, 16, 31, 64, 129, 257};
    for (size_t k = 0; k < sizeof sizes / sizeof *sizes; ++k) {
        size_t n = sizes[k];
        for (size_t i = 0; i < page; ++i) lo[i] = (unsigned char)(i * 29 + 3);
        errno = EBUSY;
        if (mempcpy(hi - n, lo, n) != hi || errno != EBUSY) return 3;
        for (size_t i = 0; i < page; ++i) {
            size_t from = i < page - n ? i : i - (page - n);
            if (lo[i] != (unsigned char)(from * 29 + 3)) return 4;
        }
        for (int direction = -1; direction <= 1; ++direction) {
            for (size_t i = 0; i < page; ++i) lo[i] = (unsigned char)(i * 41 + 27);
            size_t edge = direction > 0 ? page - n - 1 : 0;
            size_t from = edge + (direction < 0), to = edge + (direction > 0);
            errno = EDOM;
            bcopy(lo + from, lo + to, n);
            if (errno != EDOM) return 5;
            for (size_t i = 0; i < page; ++i) {
                size_t old = to <= i && i < to + n ? from + i - to : i;
                if (lo[i] != (unsigned char)(old * 41 + 27)) return 6;
            }
        }
    }
    if (munmap(p, page * 3)) return 7;
    puts("PASS bcopy and mempcpy: guarded frames, overlap order and original destination end");
    return 0;
}

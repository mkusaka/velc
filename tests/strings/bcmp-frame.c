#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <strings.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    static const size_t lengths[] = {0, 1, 2, 15, 17, 65, 129, 257};
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 1024) return 1;
    size_t page = (size_t)raw;
    unsigned char *p = mmap(0, page * 5, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return 2;
    unsigned char *a = p + page, *b = p + 3 * page;
    if (mprotect(a, page, PROT_READ | PROT_WRITE) ||
        mprotect(b, page, PROT_READ | PROT_WRITE)) return 3;
    for (size_t i = 0; i < page; ++i) a[i] = b[i] = 0xa0;
    a[page - 1] = 0x81;
    b[page - 1] = 0xfe;
    if (mprotect(a, page, PROT_READ) || mprotect(b, page, PROT_READ)) return 4;
    errno = EBUSY;
    for (size_t i = 0; i < sizeof lengths / sizeof *lengths; ++i) {
        size_t n = lengths[i];
        unsigned char *x = a + page - n, *y = b + page - n;
        if (bcmp(x, y, n) != (n ? -125 : 0) || bcmp(y, x, n) != (n ? 125 : 0)) return 5;
        if (bcmp(x, x, n) || bcmp(a, b, n) || bcmp(x - 1, x, n) != (n ? 31 : 0)) return 6;
    }
    if (errno != EBUSY || munmap(p, page * 5)) return 7;
    puts("PASS bcmp: exact pinned byte difference and read-only overlap guards");
    return 0;
}

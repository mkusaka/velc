#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    static void (*const zero[])(void *, size_t) = {bzero, explicit_bzero};
    static const size_t lengths[] = {0, 1, 7, 16, 31, 64, 129, 257, 2049};
    long raw = sysconf(_SC_PAGESIZE);
    if (raw < 4096) return 1;
    size_t page = (size_t)raw;
    unsigned char *p = mmap(0, 3 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p + page, page, PROT_READ | PROT_WRITE)) return 2;
    unsigned char *base = p + page;
    for (size_t api = 0; api < sizeof zero / sizeof *zero; ++api) {
        unsigned char fresh[69];
        fresh[0] = fresh[68] = 0xb7;
        zero[api](fresh + 1, 67);
        if (fresh[0] != 0xb7 || fresh[68] != 0xb7) return 3;
        for (size_t i = 1; i < 68; ++i) if (fresh[i] != 0) return 4;
        for (size_t k = 0; k < sizeof lengths / sizeof *lengths; ++k) {
            size_t n = lengths[k];
            for (int tail = 0; tail <= 1; ++tail) {
                size_t begin = tail ? page - n : 0;
                for (size_t i = 0; i < page; ++i) base[i] = 0xa7;
                errno = EBUSY;
                zero[api](base + begin, n);
                if (errno != EBUSY) return 5;
                for (size_t i = 0; i < page; ++i)
                    if (base[i] != (begin <= i && i < begin + n ? 0 : 0xa7)) return 6;
            }
        }
    }
    if (munmap(p, 3 * page)) return 7;
    puts("PASS bzero and explicit_bzero: exact zero frame at both guards");
    return 0;
}

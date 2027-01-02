#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

int main(void)
{
    const size_t page = (size_t)sysconf(_SC_PAGESIZE);
    if (page < 4096 || page % sizeof(wchar_t)) return 1;
    char *mem = mmap(NULL, 3*page, PROT_NONE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0);
    if (mem == MAP_FAILED || mprotect(mem+page, page, PROT_READ|PROT_WRITE)) return 2;
    wchar_t *end = (wchar_t *)(mem+2*page);
    errno = 73;
    if (wcsnlen(NULL, 0) != 0 || wcsnlen(end, 0) != 0 || errno != 73) return 3;
    for (size_t k = 1; k <= 96; ++k) {
        wchar_t *p = end-k;
        for (size_t i = 0; i < k; ++i) p[i] = (wchar_t)(1+i);
        if (wcsnlen(p, k) != k || wcsnlen(p, k-1) != k-1) return 4;
        p[k-1] = 0;
        if (wcsnlen(p, SIZE_MAX) != k-1 || wcsnlen(p, k) != k-1) return 5;
        p[k/2] = 0;
        if (wcsnlen(p, k) != k/2 || errno != 73) return 6;
    }
    if (munmap(mem, 3*page)) return 7;
    puts("PASS wcsnlen: bounded, first-NUL and zero-storage guards");
    return 0;
}

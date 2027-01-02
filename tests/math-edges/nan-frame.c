#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static double (*volatile nan64)(const char *) = nan;
static float (*volatile nan32)(const char *) = nanf;

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) return 1;
    char *p = mmap(NULL, 2 * (size_t)page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p, (size_t)page, PROT_READ | PROT_WRITE)) return 2;
    p[page - 1] = 0;
    if (mprotect(p, (size_t)page, PROT_READ)) return 3;
    const char *tags[] = {"", "0x123", "not_a_number", p + page - 1, NULL, p + page};
    if (feclearexcept(FE_ALL_EXCEPT) || feraiseexcept(FE_INEXACT)) return 4;
    int flags = fetestexcept(FE_ALL_EXCEPT), mode = fegetround();
    for (size_t i = 0; i < sizeof(tags) / sizeof(*tags); ++i) {
        errno = EINTR;
        double d = nan64(tags[i]);
        float f = nan32(tags[i]);
        if (errno != EINTR) return 5;
        uint64_t u;
        uint32_t v;
        memcpy(&u, &d, sizeof(u));
        memcpy(&v, &f, sizeof(v));
        if (u != UINT64_C(0x7ff8000000000000) || v != UINT32_C(0x7fc00000)) return 6;
        if (fetestexcept(FE_ALL_EXCEPT) != flags || fegetround() != mode) return 7;
    }
    if (munmap(p, 2 * (size_t)page)) return 8;
    puts("PASS binary32 and binary64 quiet NaNs, tag guards, errno and fenv");
    return 0;
}

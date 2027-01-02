#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page < BUFSIZ) return 1;
    char *map = mmap(NULL, 2 * (size_t)page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (map == MAP_FAILED || mprotect(map, page, PROT_READ | PROT_WRITE)) return 2;
    for (int mode = -1; mode <= _IONBF; ++mode) {
        for (size_t n = 7; n <= 9; ++n) {
            FILE *f = tmpfile();
            if (!f) return 3;
            char *buf = map + page - n;
            for (size_t i = 0; i < n; ++i) buf[i] = (char)(i + 41);
            errno = EBUSY;
            int r = setvbuf(f, buf, mode, n);
            size_t cap = __fbufsize(f);
            if (r != (mode < 0 ? -1 : 0) || errno != EBUSY || !!__flbf(f) != (mode == _IOLBF && cap != 0)) return 4;
            printf("mode=%d supplied=%zu capacity=%zu\n", mode, n, cap);
            if (fclose(f)) return 5;
            for (size_t i = 0; i < n; ++i) if (buf[i] != (char)(i + 41)) return 12;
        }
    }
    FILE *f = tmpfile();
    if (!f) return 6;
    errno = EBUSY;
    if (setvbuf(f, NULL, _IOLBF, SIZE_MAX) || errno != EBUSY || !__flbf(f)) return 7;
    printf("no replacement capacity=%zu\n", __fbufsize(f));
    if (fclose(f)) return 8;
    f = tmpfile();
    if (!f) return 9;
    errno = EBUSY;
    setlinebuf(f);
    if (errno != EBUSY || !__flbf(f) || fclose(f)) return 10;
    errno = EBUSY;
    setlinebuf(stderr);
    if (errno != EBUSY || __flbf(stderr) || __fbufsize(stderr)) return 13;
    if (munmap(map, 2 * (size_t)page)) return 11;
    puts("PASS setvbuf configuration frames");
    return 0;
}

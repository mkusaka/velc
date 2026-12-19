#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void) {
    long page = sysconf(_SC_PAGESIZE);
    if (page != 4096) return 1;
    const size_t n = (size_t)page;
    int fd = memfd_create("velc-remap-test", MFD_CLOEXEC);
    if (fd < 0 || ftruncate(fd, (off_t)(2*n))) return 2;
    void *map = mmap(0, 2*n, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (map == MAP_FAILED) return 3;
    volatile unsigned char *p = map;
    p[0] = 'a'; p[n] = 'b';
    errno = EDOM;
    if (remap_file_pages(map, n, -1, 1, 0) != -1 || errno != EINVAL ||
        p[0] != 'a' || p[n] != 'b') return 4;
    errno = EDOM;
    if (remap_file_pages(map, n, 0, 1, 0) != 0 || errno != EDOM ||
        p[0] != 'b' || p[n] != 'b') return 5;
    unsigned char bytes[2];
    p[0] = 'c';
    if (p[n] != 'c' || pread(fd, bytes, 1, 0) != 1 || bytes[0] != 'a' ||
        pread(fd, bytes + 1, 1, (off_t)n) != 1 || bytes[1] != 'c') return 6;
    if (munmap(map, 2*n) || close(fd)) return 7;
    puts("owned anonymous memfd, real remap and alias write-back; invalid prot and errno");
    return 0;
}

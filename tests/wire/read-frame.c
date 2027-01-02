#define _GNU_SOURCE
#include <arpa/nameser.h>
#include <errno.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page < 16) return 1;
    unsigned char *p = mmap(0, 3 * (size_t)page, PROT_NONE,
                            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return 2;
    unsigned char *first = p + page, *end = first + page;
    if (mprotect(first, (size_t)page, PROT_READ | PROT_WRITE)) return 3;
    first[0] = end[-4] = 0x81;
    first[1] = end[-3] = 0xfe;
    first[2] = end[-2] = 0x32;
    first[3] = end[-1] = 0xa7;
    if (mprotect(first, (size_t)page, PROT_READ)) return 4;
    errno = EBUSY;
    if (ns_get16(first) != 0x81feu || ns_get16(end - 2) != 0x32a7u ||
        ns_get16(first + 1) != 0xfe32u || ns_get32(first) != 0x81fe32a7ul ||
        ns_get32(end - 4) != 0x81fe32a7ul || ns_get32(end - 5) != 0x0081fe32ul ||
        errno != EBUSY) return 5;
    if (munmap(p, 3 * (size_t)page)) return 6;
    puts("PASS ns_get16/ns_get32: exact octets at read-only guards and unaligned addresses");
    return 0;
}

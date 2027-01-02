#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) return 1;
    char **slot = mmap(NULL, (size_t)page * 2, PROT_READ | PROT_WRITE,
                       MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
    if (slot == MAP_FAILED) return 2;
    *slot = NULL;
    char *guard = (char *)slot + page;
    if (mprotect(slot, (size_t)page, PROT_READ) || mprotect(guard, (size_t)page, PROT_NONE)) return 3;
    if (strsep(slot, guard) != NULL || *slot != NULL) return 4;
    if (munmap(slot, (size_t)page * 2)) return 5;
    const char unchanged[] = "word";
    char *p = (char *)unchanged;
    if (strsep(&p, ",") != unchanged || p != NULL) return 6;
    char a[] = "xbZb";
    p = a;
    if (strsep(&p, a + 2) != a || p != a + 2 || memcmp(a, "x\0Zb", sizeof a)) return 7;
    char b[] = "xbZb";
    char *next; /* The first call does not read this cell. */
    if (strtok_r(b, b + 2, &next) != b || next != b + 2 || memcmp(b, "x\0Zb", sizeof b)) return 8;
    if (strtok_r(NULL, "Zb", &next) != NULL || next != NULL) return 9;
    char c[] = ":a::b:";
    if (strtok_r(c, ":", &next) != c + 1 || next != c + 3) return 10;
    if (strtok_r(NULL, ":", &next) != c + 4 || next != c + 6) return 11;
    if (strtok_r(NULL, ":", &next) != NULL || next != NULL) return 12;
    /* strsep has no restrict: an empty delimiter string read from the cell itself. */
    static _Alignas(256) char d[] = "abc";
    p = d;
    if (strsep(&p, (const char *)&p) != d || p != NULL || memcmp(d, "abc", sizeof d)) return 13;
    puts("Tokenizer frames: null slot, shared reads, first call and continuation");
    return 0;
}

#define _GNU_SOURCE 1
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#define CHECK(x) do { if (!(x)) { fprintf(stderr,"line %d\n", __LINE__); exit(91); } } while (0)
_Static_assert(L_ctermid == 20, "pinned POSIX header limit");
static const char expected[] = "/dev/tty";
int main(void)
{
    char buf[L_ctermid];
    memset(buf, 0x5a, sizeof(buf));
    errno = 91;
    char *r = ctermid(NULL);
    CHECK(r && r == ctermid(NULL) && memcmp(expected,r,sizeof(expected)) == 0 && errno == 91);
    CHECK(ctermid(buf) == buf && memcmp(buf,expected,sizeof(expected)) == 0 && errno == 91);
    for (size_t i = sizeof(expected); i < sizeof(buf); ++i) CHECK(buf[i] == 0x5a);
    long page = sysconf(_SC_PAGESIZE);
    CHECK(page >= 512 && page < 65536);
    char *map = mmap(NULL,(size_t)page * 2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    CHECK(map != MAP_FAILED && !mprotect(map+page,(size_t)page,PROT_NONE));
    char *end = map + page - sizeof(expected);
    end[-1] = 0x5a; errno = 92;
    CHECK(ctermid(end) == end && end[-1] == 0x5a && !memcmp(end,expected,sizeof(expected)) && errno == 92);
    CHECK(!munmap(map,(size_t)page * 2));
    puts("ctermid: exact path/NUL, pointer identity, errno, no trailing write");
    return 0;
}

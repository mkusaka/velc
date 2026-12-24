#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/time.h>

int main(void)
{
    struct guarded { unsigned long before; struct timeval out; unsigned long after; };
    struct guarded g = { 0x387eUL, { 17, -1 }, 0x378fUL };
    errno = 19;
    if (adjtime(NULL, NULL) != 0 || errno != 19) return 1;
    errno = 19;
    if (adjtime(NULL, &g.out) != 0 || errno != 19) return 2;
    if (g.before != 0x387eUL || g.after != 0x378fUL ||
        g.out.tv_usec < 0 || g.out.tv_usec >= 1000000) return 3;
    return puts("PASS adjtime read-only query, normalized optional output and redzones") < 0;
}

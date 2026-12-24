#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/timex.h>
#include <time.h>

/* Independent zero-mode records: do not reuse a kernel-modified input. */
int main(void)
{
    struct timex a = {0};
    struct timex b = {0};
    struct timex c = {0};
    errno = 73;
    int x = adjtimex(&a);
    if (x < TIME_OK || x > TIME_ERROR || errno != 73) return 11;
    errno = 73;
    int y = clock_adjtime(CLOCK_REALTIME, &b);
    if (y < TIME_OK || y > TIME_ERROR || errno != 73) return 12;
    errno = 73;
    if (clock_adjtime(CLOCK_MONOTONIC, &c) != -1) return 13;
    if (errno != EINVAL && errno != EOPNOTSUPP) return 14;
    printf("two realtime read queries; monotonic errno=%d\n", errno);
    return 0;
}

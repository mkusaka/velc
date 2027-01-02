#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

_Static_assert(sizeof(struct tm) == 56 && _Alignof(struct tm) == 8, "LP64 tm");
_Static_assert(offsetof(struct tm, tm_year) == 20 && offsetof(struct tm, tm_zone) == 48,
               "native UTC record offsets");

int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) return 1;
    void *guard = mmap(NULL, (size_t)page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (guard == MAP_FAILED) return 2;
    time_t huge = LLONG_MAX;
    errno = EBUSY;
    if (gmtime_r(&huge, guard) || errno != EOVERFLOW) return 3;
    struct tm tm;
    memset(&tm, 0x53, sizeof tm);
    tm.tm_year = INT_MAX;
    tm.tm_mon = 12;
    tm.tm_mday = 1;
    tm.tm_hour = tm.tm_min = tm.tm_sec = 0;
    unsigned char before[sizeof tm];
    memcpy(before, &tm, sizeof tm);
    errno = EBUSY;
    if (timegm(&tm) != -1 || errno != EOVERFLOW || memcmp(before, &tm, sizeof tm)) return 4;
    struct tm six;
    six.tm_year = 69; six.tm_mon = 11; six.tm_mday = 31;
    six.tm_hour = 23; six.tm_min = 59; six.tm_sec = 59;
    errno = EBUSY;
    if (timegm(&six) != -1 || errno != EBUSY || six.tm_wday != 3 || six.tm_yday != 364 ||
        six.tm_isdst != 0 || six.tm_gmtoff != 0 || strcmp(six.tm_zone, "UTC")) return 5;
    const time_t epoch = 0;
    if (gmtime_r(&epoch, &tm) != &tm || errno != EBUSY || tm.tm_year != 70 || tm.tm_mon != 0 ||
        tm.tm_mday != 1 || tm.tm_wday != 4 || tm.tm_yday != 0 || strcmp(tm.tm_zone, "UTC")) return 6;
    if (munmap(guard, (size_t)page)) return 7;
    puts("UTC conversion: overflow frames and valid negative-one result");
    return 0;
}

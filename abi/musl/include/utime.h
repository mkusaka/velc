#ifndef VELC_UTIME_H
#define VELC_UTIME_H
#include <bits/types.h>
struct utimbuf { time_t actime, modtime; };
__VELC_BEGIN
int utime(const char *, const struct utimbuf *);
__VELC_END
#endif

#ifndef VELC_SYS_TIMEB_H
#define VELC_SYS_TIMEB_H
#include <bits/types.h>
struct timeb { time_t time; unsigned short millitm; short timezone, dstflag; };
__VELC_BEGIN
int ftime(struct timeb *);
__VELC_END
#endif

#ifndef VELC_SYS_TIMES_H
#define VELC_SYS_TIMES_H
#include <bits/types.h>
struct tms { clock_t tms_utime, tms_stime, tms_cutime, tms_cstime; };
__VELC_BEGIN
clock_t times(struct tms *);
__VELC_END
#endif

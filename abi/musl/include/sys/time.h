#ifndef VELC_SYS_TIME_H
#define VELC_SYS_TIME_H
#include <features.h>
#include <bits/types.h>
struct timeval { time_t tv_sec; suseconds_t tv_usec; };
struct itimerval { struct timeval it_interval, it_value; };
#define ITIMER_REAL 0
#define ITIMER_VIRTUAL 1
#define ITIMER_PROF 2
__VELC_BEGIN
int getitimer(int, struct itimerval *);
int setitimer(int, const struct itimerval *__restrict, struct itimerval *__restrict);
int gettimeofday(struct timeval *__restrict, void *__restrict);
int utimes(const char *, const struct timeval [2]);
#ifdef __VELC_EXT
int adjtime(const struct timeval *, struct timeval *);
int futimes(int, const struct timeval [2]);
int lutimes(const char *, const struct timeval [2]);
#endif
#ifdef _GNU_SOURCE
int futimesat(int, const char *, const struct timeval [2]);
#endif
__VELC_END
#endif

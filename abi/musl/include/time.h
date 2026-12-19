#ifndef VELC_TIME_H
#define VELC_TIME_H
#include <features.h>
#include <stddef.h>
#include <bits/timespec.h>
#define TIME_UTC 1
#define CLOCKS_PER_SEC 1000000L
#ifdef __VELC_POSIX
#define CLOCK_REALTIME 0
#define CLOCK_MONOTONIC 1
#define CLOCK_PROCESS_CPUTIME_ID 2
#define CLOCK_THREAD_CPUTIME_ID 3
#define CLOCK_MONOTONIC_RAW 4
#define CLOCK_REALTIME_COARSE 5
#define CLOCK_MONOTONIC_COARSE 6
#define CLOCK_BOOTTIME 7
#define CLOCK_REALTIME_ALARM 8
#define CLOCK_BOOTTIME_ALARM 9
#define CLOCK_TAI 11
#define TIMER_ABSTIME 1
struct itimerspec {struct timespec it_interval, it_value;};
#endif
struct tm {
    int tm_sec, tm_min, tm_hour, tm_mday, tm_mon, tm_year;
    int tm_wday, tm_yday, tm_isdst;
#ifdef __VELC_EXT
    long tm_gmtoff;
    const char *tm_zone;
#else
    long __tm_gmtoff;
    const char *__tm_zone;
#endif
};
__VELC_BEGIN
time_t mktime(struct tm *);
struct tm *localtime(const time_t *);
char *ctime(const time_t *);
#ifdef __VELC_POSIX
struct tm *localtime_r(const time_t *__restrict, struct tm *__restrict);
char *ctime_r(const time_t *, char *);
extern char *tzname[2];
void tzset(void);
#endif
#ifdef __VELC_EXT
extern long timezone;
extern int daylight;
#endif
struct tm *gmtime(const time_t *);
char *asctime(const struct tm *);
size_t strftime(char *__restrict, size_t, const char *__restrict, const struct tm *__restrict);
#if defined(_XOPEN_SOURCE) || defined(_BSD_SOURCE) || defined(_GNU_SOURCE)
char *strptime(const char *__restrict, const char *__restrict, struct tm *__restrict);
extern int getdate_err;
struct tm *getdate(const char *);
#endif
#ifdef __VELC_POSIX
#ifndef VELC_LOCALE_T
#define VELC_LOCALE_T
typedef struct __locale_struct *locale_t;
#endif
size_t strftime_l(char *__restrict, size_t, const char *__restrict, const struct tm *__restrict, locale_t);
struct tm *gmtime_r(const time_t *__restrict, struct tm *__restrict);
char *asctime_r(const struct tm *__restrict, char *__restrict);
#endif
#ifdef __VELC_EXT
time_t timegm(struct tm *);
#endif
int timespec_get(struct timespec *, int);
time_t time(time_t *);
clock_t clock(void);
double difftime(time_t, time_t);
#ifdef __VELC_POSIX
int clock_settime(clockid_t, const struct timespec *);
int clock_gettime(clockid_t, struct timespec *);
int clock_getres(clockid_t, struct timespec *);
int clock_getcpuclockid(pid_t, clockid_t *);
int clock_nanosleep(clockid_t, int, const struct timespec *, struct timespec *);
int nanosleep(const struct timespec *, struct timespec *);
struct sigevent;
int timer_create(clockid_t, struct sigevent *__restrict, timer_t *__restrict);
int timer_delete(timer_t);
int timer_gettime(timer_t, struct itimerspec *);
int timer_getoverrun(timer_t);
int timer_settime(timer_t, int, const struct itimerspec *__restrict, struct itimerspec *__restrict);
#endif
__VELC_END
#endif

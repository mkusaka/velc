#ifndef VELC_SYS_TIMERFD_H
#define VELC_SYS_TIMERFD_H
#include <time.h>
#include <fcntl.h>
struct itimerspec;
#define TFD_NONBLOCK O_NONBLOCK
#define TFD_CLOEXEC O_CLOEXEC
#define TFD_TIMER_ABSTIME 1
#define TFD_TIMER_CANCEL_ON_SET 2
__VELC_BEGIN
int timerfd_create(int, int);
int timerfd_gettime(int, struct itimerspec *);
int timerfd_settime(int, int, const struct itimerspec *, struct itimerspec *);
__VELC_END
#endif

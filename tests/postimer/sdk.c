#include <signal.h>
#include <time.h>
#include <sys/times.h>
#include <stddef.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"layout")
#else
#define A(cond) _Static_assert(cond,"layout")
#endif
A(sizeof(struct sigevent)==64);
A(offsetof(struct sigevent,sigev_notify)==12);
A(offsetof(struct sigevent,sigev_notify_thread_id)==16);
A(sizeof(struct itimerspec)==32);
A(sizeof(struct tms)==32);
A(SIGEV_SIGNAL==0 && SIGEV_NONE==1 && SIGEV_THREAD==2 && SIGEV_THREAD_ID==4);
int (*init_timer)(clockid_t,struct sigevent *,timer_t *)=timer_create;
int (*drop_timer)(timer_t)=timer_delete;
int (*read_timer)(timer_t,struct itimerspec *)=timer_gettime;
int (*timer_over)(timer_t)=timer_getoverrun;
int (*write_timer)(timer_t,int,const struct itimerspec *,struct itimerspec *)=timer_settime;
clock_t (*clock_times)(struct tms *)=times;

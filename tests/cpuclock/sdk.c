#include <time.h>
#ifdef __cplusplus
static_assert(sizeof(clock_t)==8 && sizeof(time_t)==8 && sizeof(clockid_t)==4,"LP64");
#else
_Static_assert(sizeof(clock_t)==8 && sizeof(time_t)==8 && sizeof(clockid_t)==4,"LP64");
#endif
clock_t (*cpu_ticks_api)(void)=clock;
double (*delta_api)(time_t,time_t)=difftime;
int (*pid_cpu_clockid)(pid_t,clockid_t*)=clock_getcpuclockid;

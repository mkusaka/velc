#include <sched.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(struct sched_param),__alignof__(struct sched_param),
offsetof(struct sched_param,sched_priority),sizeof(struct timespec),
SCHED_OTHER,SCHED_FIFO,SCHED_RR,SCHED_BATCH,SCHED_IDLE,SCHED_DEADLINE,SCHED_RESET_ON_FORK
#ifdef _GNU_SOURCE
,sizeof(cpu_set_t),CPU_SETSIZE
#endif
};
int (*y)(void)=sched_yield;
int (*mn)(int)=sched_get_priority_min;
int (*mx)(int)=sched_get_priority_max;
int (*rr)(pid_t,struct timespec *)=sched_rr_get_interval;
#ifdef _GNU_SOURCE
int (*cpu)(void)=sched_getcpu;
int (*count)(size_t,const cpu_set_t *)=__sched_cpucount;
#else
#ifdef CPU_COUNT
#error GNU CPU_COUNT macro leaked into strict mode
#endif
#endif

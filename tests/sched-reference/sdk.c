#include <sched.h>
int (*getp)(pid_t,struct sched_param*)=sched_getparam;
int (*getsched)(pid_t)=sched_getscheduler;
int (*setp)(pid_t,const struct sched_param*)=sched_setparam;
int (*setsched)(pid_t,int,const struct sched_param*)=sched_setscheduler;

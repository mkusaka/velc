#include <pthread.h>
#include <stddef.h>
#include <sched.h>
const unsigned long layout[]={sizeof(pthread_attr_t),__alignof__(pthread_attr_t),
sizeof(pthread_mutexattr_t),sizeof(pthread_condattr_t),sizeof(pthread_barrierattr_t),
sizeof(struct sched_param),offsetof(struct sched_param,sched_priority),PTHREAD_CREATE_JOINABLE,
PTHREAD_CREATE_DETACHED,PTHREAD_SCOPE_SYSTEM,PTHREAD_SCOPE_PROCESS,
PTHREAD_INHERIT_SCHED,PTHREAD_EXPLICIT_SCHED,PTHREAD_PRIO_NONE,PTHREAD_PRIO_PROTECT};
int (*a)(pthread_attr_t *,int)=pthread_attr_setschedpolicy;
int (*b)(pthread_attr_t *,const struct sched_param *)=pthread_attr_setschedparam;
int (*c)(const pthread_attr_t *,struct sched_param *)=pthread_attr_getschedparam;
int (*d)(const pthread_attr_t *,void **,size_t *)=pthread_attr_getstack;
int (*e)(pthread_mutexattr_t *,int)=pthread_mutexattr_settype;
int (*f)(const pthread_condattr_t *,clockid_t *)=pthread_condattr_getclock;
int (*g)(pthread_barrierattr_t *,int)=pthread_barrierattr_setpshared;

#include <pthread.h>
#include <signal.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(union sigval),__alignof__(union sigval),
    sizeof(siginfo_t),__alignof__(siginfo_t),offsetof(siginfo_t,si_pid),offsetof(siginfo_t,si_value),
    sizeof(pthread_t),sizeof(clockid_t),(unsigned long)SI_QUEUE};
int (*s)(pid_t,int,union sigval)=sigqueue;
int (*c)(pthread_t,clockid_t *)=pthread_getcpuclockid;

#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <errno.h>

#ifdef VELC_PRIVATE
extern uint64_t __velc_cancel_lease_self(void);
extern int __velc_cancel_request_ticket(uint64_t);

uint64_t transport_ticket(void){return __velc_cancel_lease_self();}
int transport_post(pthread_t t,uint64_t k)
{
    (void)t; /* Match a self-issued native ticket, not a supplied TCB address. */
    return (__velc_cancel_request_ticket(k)==1&&__velc_cancel_request_ticket(k)==0)?0:EINVAL;
}
int transport_retired(uint64_t k){return __velc_cancel_request_ticket(k)==-ESRCH?0:EINVAL;}
#elif defined(MUSL_REFERENCE)
uint64_t transport_ticket(void){return 1;}
int transport_post(pthread_t t,uint64_t k){return k==1?pthread_cancel(t):EINVAL;}
int transport_retired(uint64_t k){return k==1?0:EINVAL;}
#else
uint64_t transport_ticket(void){return 0;}
int transport_post(pthread_t t,uint64_t k){(void)t;(void)k;return ENOSYS;}
int transport_retired(uint64_t k){(void)k;return ENOSYS;}
#endif

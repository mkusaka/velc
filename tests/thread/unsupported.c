#include <pthread.h>
#include <errno.h>
#include <string.h>
#define C(x,n) do{if(!(x))return n;}while(0)
int main(void) {
    pthread_mutexattr_t a;
    pthread_mutex_t m;
    pthread_condattr_t b;
    pthread_cond_t c;
    char ms[sizeof(m)],cs[sizeof(c)];
    errno=177;
    memset(&m,0x75,sizeof(m));memcpy(ms,&m,sizeof(m));
    memset(&c,0x57,sizeof(c));memcpy(cs,&c,sizeof(c));
    C(pthread_mutexattr_init(&a)==0 && pthread_mutexattr_setpshared(&a,1)==0 && pthread_mutexattr_setprotocol(&a,PTHREAD_PRIO_INHERIT)==0 &&
      pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)==0 && pthread_mutex_init(&m,&a)==ENOTSUP && !memcmp(ms,&m,sizeof(m)),101);
    C(pthread_condattr_init(&b)==0 && pthread_condattr_setclock(&b,4)==0 &&
      pthread_cond_init(&c,&b)==ENOTSUP && !memcmp(cs,&c,sizeof(c)),102);
    C(pthread_mutexattr_init(&a)==0 && pthread_mutexattr_setprotocol(&a,PTHREAD_PRIO_INHERIT)==0 &&
      pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)==0 && pthread_mutex_init(&m,&a)==ENOTSUP && !memcmp(ms,&m,sizeof(m)),104);
    C(errno==177,103);
    return 44;
}

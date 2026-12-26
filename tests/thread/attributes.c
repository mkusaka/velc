/* Init functions accept every attribute that the attribute functions accept:
   shared, robust and priority-inheriting mutexes, and any clock number. */
#include <pthread.h>
#include <errno.h>
#include <string.h>
#define C(x,n) do{if(!(x))return n;}while(0)
int main(void) {
    pthread_mutexattr_t a;
    pthread_mutex_t m;
    pthread_condattr_t b;
    pthread_cond_t c;
    errno=177;
    memset(&m,0x75,sizeof(m));
    memset(&c,0x57,sizeof(c));
    C(pthread_mutexattr_init(&a)==0 && pthread_mutexattr_setpshared(&a,1)==0 && pthread_mutexattr_setprotocol(&a,PTHREAD_PRIO_INHERIT)==0 &&
      pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)==0 && pthread_mutex_init(&m,&a)==0,101);
    C(pthread_mutex_lock(&m)==0 && pthread_mutex_trylock(&m)==EBUSY && pthread_mutex_unlock(&m)==0 && pthread_mutex_destroy(&m)==0,105);
    C(pthread_condattr_init(&b)==0 && pthread_condattr_setclock(&b,2)==EINVAL && pthread_condattr_setclock(&b,4)==0 &&
      pthread_cond_init(&c,&b)==0 && pthread_cond_signal(&c)==0 && pthread_cond_destroy(&c)==0,102);
    memset(&m,0x75,sizeof(m));
    C(pthread_mutexattr_init(&a)==0 && pthread_mutexattr_setprotocol(&a,PTHREAD_PRIO_INHERIT)==0 &&
      pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)==0 && pthread_mutex_init(&m,&a)==0,104);
    C(pthread_mutex_lock(&m)==0 && pthread_mutex_trylock(&m)==EBUSY && pthread_mutex_unlock(&m)==0 && pthread_mutex_destroy(&m)==0,106);
    C(errno==177,103);
    return 44;
}

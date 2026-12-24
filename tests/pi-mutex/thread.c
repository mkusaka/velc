#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#define C(x) do{if(!(x)){fprintf(stderr,"pthread PI line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
struct fixture {pthread_mutex_t m; _Atomic int entered; int handoffs;};
enum { N=4, ROUNDS=700 };
static void* worker(void *p) {
 struct fixture*f=p;atomic_fetch_add_explicit(&f->entered,1,memory_order_release);
 if(pthread_mutex_unlock(&f->m)!=EPERM)return (void*)1;
 for(int i=0;i<ROUNDS;i++){if(pthread_mutex_lock(&f->m))return (void*)2;f->handoffs++;if(pthread_mutex_unlock(&f->m))return (void*)3;}
 return 0;
}
static void *deadline(void*p){struct timespec end;if(clock_gettime(CLOCK_REALTIME,&end))return (void*)5;
 end.tv_nsec+=3000000;if(end.tv_nsec>=1000000000){end.tv_sec++;end.tv_nsec-=1000000000;}
 return (void*)(intptr_t)pthread_mutex_timedlock(p,&end);
}
static int run(int kind){
 struct fixture f={0};pthread_mutexattr_t a;pthread_t timed,workers[N];void*r;
 C(!pthread_mutexattr_init(&a));C(!pthread_mutexattr_setprotocol(&a,PTHREAD_PRIO_INHERIT)&&!pthread_mutexattr_settype(&a,kind));
 C(!pthread_mutex_init(&f.m,&a)&&!pthread_mutexattr_destroy(&a)&&!pthread_mutex_lock(&f.m));
 if(kind==PTHREAD_MUTEX_RECURSIVE){C(!pthread_mutex_trylock(&f.m)&&!pthread_mutex_unlock(&f.m));}
 if(kind==PTHREAD_MUTEX_ERRORCHECK){C(pthread_mutex_trylock(&f.m)==EBUSY&&pthread_mutex_lock(&f.m)==EDEADLK);}
 C(!pthread_create(&timed,0,deadline,&f.m)&&!pthread_join(timed,&r)&&(intptr_t)r==ETIMEDOUT);
 for(int i=0;i<N;i++)C(!pthread_create(&workers[i],0,worker,&f));
 while(atomic_load_explicit(&f.entered,memory_order_acquire)!=N)sched_yield();
 // x86-64 Linux/musl futex owner word: check actual kernel waiter bit before release.
 uint32_t *w=(uint32_t*)((char*)&f.m+4);while(!(__atomic_load_n(w,__ATOMIC_ACQUIRE)&UINT32_C(0x80000000)))sched_yield();
 C(!pthread_mutex_unlock(&f.m));
 for(int i=0;i<N;i++)C(!pthread_join(workers[i],&r)&&!r);
 C(f.handoffs==N*ROUNDS&&!pthread_mutex_destroy(&f.m));return 0;
}
int main(void){C(!run(PTHREAD_MUTEX_NORMAL)&&!run(PTHREAD_MUTEX_RECURSIVE)&&!run(PTHREAD_MUTEX_ERRORCHECK));puts("8400 private PI protected updates; registered kernel waiter bit and expired deadline");return 0;}

#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdlib.h>
#include <unistd.h>
#include <errno.h>
static pthread_mutex_t lock=PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond=PTHREAD_COND_INITIALIZER;
static int worker_tid,done;
static void *worker(void *arg){
 (void)arg;
 if(pthread_mutex_lock(&lock))return (void*)1;
 worker_tid=gettid();
 if(pthread_cond_broadcast(&cond))return (void*)2;
 while(!done)if(pthread_cond_wait(&cond,&lock))return (void*)3;
 return (void*)(uintptr_t)pthread_mutex_unlock(&lock);
}
struct I{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct I*p;};
#define RET(n) {6,0,0,n}
#define TRAP RET(0x30000)
#define ALLOW RET(0x7fff0000)
#define GUARD_TID(n) {0x15,0,4,n},{0x20,0,0,16},{0x15,1,0,(uint32_t)tid},TRAP,ALLOW
static int guard(int tid){
 struct I f[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},TRAP,{0x20,0,0,0},
  GUARD_TID(144),GUARD_TID(142),ALLOW};
 struct P p={sizeof f/sizeof *f,f};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
int main(void){
 pthread_t t; void *r;
 if(pthread_mutex_lock(&lock)||pthread_create(&t,NULL,worker,NULL))return 1;
 while(worker_tid==0)if(pthread_cond_wait(&cond,&lock))return 2;
 struct sched_param p;
 int old;
 if(pthread_getschedparam(t,&old,&p)||old!=SCHED_OTHER||p.sched_priority!=0)return 3;
 if(!guard(worker_tid))return 77;
 errno=EBUSY;
 int a=pthread_setschedparam(t,old,&p),b=pthread_setschedprio(t,p.sched_priority);
 if(a==EPERM||b==EPERM)return 77;
 if(a||b||errno!=EBUSY)return 4;
 if(pthread_setschedparam(t,-1,&p)!=EINVAL||errno!=EBUSY)return 5;
 if(pthread_getschedparam(t,&old,&p)||old!=SCHED_OTHER||p.sched_priority!=0)return 6;
 done=1;
 if(pthread_cond_broadcast(&cond)||pthread_mutex_unlock(&lock)||pthread_join(t,&r)||r)return 7;
 static const char s[]="pthread setters: unchanged owned live worker, invalid policy, errno preserved\n";
 return write(1,s,sizeof s-1)==(ssize_t)(sizeof s-1)?0:8;
}

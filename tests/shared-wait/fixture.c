#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#define K(x) do { if(!(x)){fprintf(stderr,"shared wait %s:%d errno=%d\n",__func__,__LINE__,errno);return 1;} } while(0)
enum { rounds=128, workers=2 };
struct shared {
 pthread_mutex_t m,nested,checked;
 pthread_cond_t event,replies,cleanup;
 int ready,round,done,history[workers],sum,closing,departing;
};
static int lock(pthread_mutex_t *m) {return pthread_mutex_lock(m);}
static int unlock(pthread_mutex_t *m) {return pthread_mutex_unlock(m);}
static int child(struct shared *s,int id) {
 K(id>=0 && id<workers);
 K(pthread_mutex_trylock(&s->nested)==EBUSY);
 K(pthread_mutex_unlock(&s->checked)==EPERM);
 struct timespec t={0,0};
 K(pthread_mutex_timedlock(&s->checked,&t)==ETIMEDOUT);
 K(!lock(&s->m));s->ready++;K(!pthread_cond_signal(&s->replies));
 for(int r=1;r<=rounds;r++){
  while(s->round<r) K(!pthread_cond_wait(&s->event,&s->m));
  K(s->round==r && s->history[id]==r-1);
  s->history[id]=r;s->sum+=r+id;s->done++;K(!pthread_cond_signal(&s->replies));
 }
 s->departing++;K(!pthread_cond_signal(&s->replies));
 while(!s->closing) K(!pthread_cond_wait(&s->cleanup,&s->m));
 K(!unlock(&s->m));return 0;
}
static struct shared *view(int fd) {return mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);}
static int run(const char *self,const char *other,int clk){
 _Static_assert(sizeof(struct shared)<=4096,"fixture size");
 int fd=memfd_create("velc-owned-shared-locks",0);K(fd>=0 && !ftruncate(fd,4096));
 struct shared *s=view(fd),*b=view(fd);K(s!=MAP_FAILED && b!=MAP_FAILED && b!=s);
 pthread_mutexattr_t ma;pthread_condattr_t ca;K(!pthread_mutexattr_init(&ma)&&!pthread_condattr_init(&ca));
 K(!pthread_mutexattr_setpshared(&ma,PTHREAD_PROCESS_SHARED)&&!pthread_condattr_setpshared(&ca,PTHREAD_PROCESS_SHARED));

#ifdef VELC_TEST_PI
 K(!pthread_mutexattr_setprotocol(&ma,PTHREAD_PRIO_INHERIT));
#endif
 K(!pthread_condattr_setclock(&ca,clk));K(!pthread_mutex_init(&s->m,&ma));
 K(!pthread_mutexattr_settype(&ma,PTHREAD_MUTEX_RECURSIVE)&&!pthread_mutex_init(&s->nested,&ma));
 K(!pthread_mutexattr_settype(&ma,PTHREAD_MUTEX_ERRORCHECK)&&!pthread_mutex_init(&s->checked,&ma));
 K(!pthread_cond_init(&s->event,&ca)&&!pthread_cond_init(&s->replies,&ca)&&!pthread_cond_init(&s->cleanup,&ca));
 K(!pthread_condattr_destroy(&ca)&&!pthread_mutexattr_destroy(&ma));
 K(!lock(&s->nested)&&!lock(&s->nested)&&!unlock(&s->nested));
 K(!lock(&s->checked)&&lock(&s->checked)==EDEADLK&&pthread_mutex_trylock(&s->checked)==EBUSY);
 struct timespec t={0,0};K(pthread_cond_timedwait(&s->event,&s->checked,&t)==ETIMEDOUT);
 t.tv_nsec=1000000000;K(pthread_cond_timedwait(&s->event,&s->checked,&t)==EINVAL);
 K(pthread_mutex_trylock(&s->checked)==EBUSY);
 char f[24];snprintf(f,sizeof f,"%d",fd);
 pid_t p[workers];for(int i=0;i<workers;i++){
  p[i]=fork();K(p[i]>=0);if(!p[i]){
#ifdef VELC_TEST_PI
   if(!i){execl(self,self,"--child-first",f,(char*)0);_Exit(4);}
#else
   if(!i){if(munmap(s,4096)||close(fd))_Exit(2);_Exit(child(b,i));}
#endif
   execl(other,other,"--child",f,(char*)0);_Exit(3);
  }
 }
 K(!munmap(b,4096)&&!close(fd));K(!lock(&s->m));
 while(s->ready!=workers) K(!pthread_cond_wait(&s->replies,&s->m));
 K(!unlock(&s->nested)&&!unlock(&s->checked));
 for(int i=1;i<=rounds;i++){
  s->done=0;s->round=i;K(!pthread_cond_broadcast(&s->event));
  while(s->done!=workers) K(!pthread_cond_wait(&s->replies,&s->m));
 }
 while(s->departing!=workers) K(!pthread_cond_wait(&s->replies,&s->m));
 s->closing=1;K(!pthread_cond_broadcast(&s->cleanup));
 // No thread can re-enter. Destruction after broadcast while holding the mutex
 // exercises the implementation's last-waiter path before reacquisition.
 K(!pthread_cond_destroy(&s->cleanup));K(!unlock(&s->m));
 for(int i=0;i<workers;i++){int v;K(waitpid(p[i],&v,0)==p[i]&&WIFEXITED(v)&&WEXITSTATUS(v)==0);}
 K(s->history[0]==rounds&&s->history[1]==rounds&&s->sum==rounds*(rounds+2));
 K(!pthread_cond_destroy(&s->event)&&!pthread_cond_destroy(&s->replies));
 K(!pthread_mutex_destroy(&s->m)&&!pthread_mutex_destroy(&s->checked)&&!pthread_mutex_destroy(&s->nested));
 K(!munmap(s,4096));(void)self;return 0;
}
int main(int n,char **v){
 if(n==3&&(!strcmp(v[1],"--child")||!strcmp(v[1],"--child-first"))){int fd=atoi(v[2]);struct shared *s=view(fd);K(s!=MAP_FAILED&&!close(fd));int r=child(s,strcmp(v[1],"--child-first")!=0);K(!munmap(s,4096));return r;}
 K(n==2);K(!run(v[0],v[1],CLOCK_REALTIME));K(!run(v[0],v[1],CLOCK_MONOTONIC));
 puts("128 broadcasts x two workers x two clocks; mixed process ABI and ordinary shared mutex/condition lifetimes OK");return 0;
}

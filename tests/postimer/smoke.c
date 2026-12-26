#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/times.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
static volatile sig_atomic_t called;
static void callback(union sigval x){called=x.sival_int;}
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int fixture(void){
 _Static_assert(sizeof(struct sigevent)==64 && _Alignof(struct sigevent)==8 && sizeof(struct itimerspec)==32 && sizeof(struct tms)==32,"LP64");
 struct tms a,b;
 clock_t start=times(&a);
 volatile unsigned n=0;
 for(unsigned i=0;i<300000;i++)n=n*31+i;
 clock_t end=times(&b);
 K((unsigned long)end-(unsigned long)start<10000UL && b.tms_utime>=a.tms_utime && b.tms_stime>=a.tms_stime);
 struct sigevent ev={.sigev_notify=SIGEV_NONE};
 const struct itimerspec zero={{0,0},{0,0}},future={{0,90000000},{1,0}};
 struct itimerspec report,old;
 timer_t t=(timer_t)(uintptr_t)INT_MAX,bad=t;
 errno=ENXIO;
 K(timer_delete(t)==-EINVAL && errno==ENXIO);
 K(timer_getoverrun(t)==-1 && errno==EINVAL);
 memset(&old,0x6a,sizeof old);report=old;
 K(timer_gettime(t,&report)==-1 && errno==EINVAL && memcmp(&report,&old,sizeof old)==0);
 K(timer_create(INT_MAX,&ev,&bad)==-1 && errno==EINVAL && bad==t);
 ev.sigev_notify=99;
 K(timer_create(CLOCK_MONOTONIC,&ev,&bad)==-1 && errno==EINVAL && bad==t);
 errno=ENXIO;
 K(timer_create(CLOCK_MONOTONIC,0,&t)==0 && errno==ENXIO && timer_delete(t)==0);
 ev.sigev_notify=SIGEV_NONE;
 K(timer_create(CLOCK_MONOTONIC,&ev,&t)==0 && timer_settime(t,0,&future,&old)==0 && memcmp(&old,&zero,sizeof old)==0);
 K(timer_gettime(t,&report)==0 && report.it_interval.tv_nsec==90000000 &&
  (report.it_value.tv_sec>0 || report.it_value.tv_nsec>0));
 K(timer_settime(t,0,&zero,&old)==0 && old.it_interval.tv_nsec==90000000);
 /* A stopped timer has nothing left. Some kernels still count down the last
    time of one with SIGEV_NONE; then the system call says so too. */
 struct itimerspec direct;
 K(syscall(SYS_timer_gettime,(int)(uintptr_t)t,&direct)==0 && timer_gettime(t,&report)==0);
 K(memcmp(&report.it_interval,&zero.it_interval,sizeof zero.it_interval)==0);
 K(!(report.it_value.tv_sec||report.it_value.tv_nsec)==!(direct.it_value.tv_sec||direct.it_value.tv_nsec));
 if(direct.it_value.tv_sec||direct.it_value.tv_nsec)fputs("this kernel counts on for a stopped timer\n",stderr);
 K(timer_getoverrun(t)==0 && timer_delete(t)==0);
 sigset_t mask,orig;
 K(sigemptyset(&mask)==0 && sigaddset(&mask,SIGUSR1)==0 && sigprocmask(SIG_BLOCK,&mask,&orig)==0);
 for(int j=0;j<2;j++) {
  ev.sigev_notify=j?SIGEV_THREAD_ID:SIGEV_SIGNAL;ev.sigev_signo=SIGUSR1;
  ev.sigev_value.sival_int=6200+j;
  if(j)ev.sigev_notify_thread_id=gettid();
  K(timer_create(CLOCK_MONOTONIC,&ev,&t)==0);
  struct itimerspec at=zero;
  K(clock_gettime(CLOCK_MONOTONIC,&at.it_value)==0);
  at.it_value.tv_nsec+=2500000;
  if(at.it_value.tv_nsec>=1000000000){at.it_value.tv_nsec-=1000000000;++at.it_value.tv_sec;}
  K(timer_settime(t,TIMER_ABSTIME,&at,0)==0);
  struct timespec wait={1,0};siginfo_t info;
  K(sigtimedwait(&mask,&info,&wait)==SIGUSR1 && info.si_code==SI_TIMER && info.si_value.sival_int==6200+j);
  K(timer_getoverrun(t)==0 && timer_delete(t)==0);
 }
 K(sigprocmask(SIG_SETMASK,&orig,0)==0);
 return 0;
}
int main(int n,char **args){
 (void)args;
 if(n>1){
  struct sigevent ev={.sigev_notify=SIGEV_THREAD,.sigev_notify_function=callback,.sigev_value.sival_int=5};
  timer_t t=0;
  const struct itimerspec soon={{0,0},{0,1000000}};
  K(timer_create(CLOCK_MONOTONIC,&ev,&t)==0 && (intptr_t)t<0 && timer_settime(t,0,&soon,0)==0);
  for(int i=0;i<2000 && !called;i++)nanosleep(&(struct timespec){0,1000000},0);
  K(called==5 && timer_delete(t)==0);
  return 74;
 }
 pid_t c=fork();K(c>=0);if(c==0)_exit(fixture());
 int st;K(waitpid(c,&st,0)==c && st==0);
 puts("owned process timers, absolute self notifications, errno contract and times accounting");
 return 73;
}

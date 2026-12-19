#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/timerfd.h>
#include <time.h>
#include <unistd.h>
#define C(cond,rc) do{if(!(cond))return rc;}while(0)
_Static_assert(sizeof(struct epoll_event)==12 && _Alignof(struct epoll_event)==1,"native epoll ABI");
_Static_assert(sizeof(struct itimerspec)==32 && sizeof(eventfd_t)==8,"native timer/event ABI");
int main(void){
  errno=0; C(epoll_create(0)<0&&errno==EINVAL,101);
  int ep=epoll_create(1); C(ep>=0&&close(ep)==0,102);
  ep=epoll_create1(EPOLL_CLOEXEC); C(ep>=0&&fcntl(ep,F_GETFD)==FD_CLOEXEC,103);
  C(epoll_create1(1)<0&&errno==EINVAL,104);
  int ef=eventfd(0,EFD_CLOEXEC|EFD_NONBLOCK); C(ef>=0&&fcntl(ef,F_GETFD)==FD_CLOEXEC,105);
  eventfd_t v=0;C(eventfd_read(ef,&v)<0&&errno==EAGAIN,106);
  struct epoll_event in={.events=EPOLLIN,.data.u64=UINT64_C(0xfedcba9887654321)},got[2];
  C(epoll_ctl(ep,EPOLL_CTL_ADD,ef,&in)==0,107);
  C(epoll_wait(ep,got,2,0)==0,108);
  C(eventfd_write(ef,6)==0&&eventfd_write(ef,9)==0,109);
  sigset_t mask;sigemptyset(&mask);sigaddset(&mask,SIGUSR1);
  C(epoll_pwait(ep,got,2,500,&mask)==1&&got[0].events==EPOLLIN&&got[0].data.u64==in.data.u64,110);
  C(eventfd_read(ef,&v)==0&&v==15,111);
  in.data.fd=17;C(epoll_ctl(ep,EPOLL_CTL_MOD,ef,&in)==0,112);
  C(epoll_ctl(ep,EPOLL_CTL_DEL,ef,0)==0,113);
  C(eventfd_write(ef,UINT64_MAX)<0&&errno==EINVAL,114);
  C(close(ef)==0,115);
  ef=eventfd(2,EFD_SEMAPHORE|EFD_NONBLOCK); C(ef>=0,116);
  C(eventfd_read(ef,&v)==0&&v==1&&eventfd_read(ef,&v)==0&&v==1&&eventfd_read(ef,&v)<0&&errno==EAGAIN,117);
  C(close(ef)==0,118);
  int t=timerfd_create(CLOCK_MONOTONIC,TFD_CLOEXEC|TFD_NONBLOCK); C(t>=0&&fcntl(t,F_GETFD)==FD_CLOEXEC,119);
  struct itimerspec z={{0,0},{0,0}},bad={{0,0},{0,1000000000}},once={{0,0},{0,2000000}},old;
  C(timerfd_gettime(t,&old)==0&&!old.it_value.tv_sec&&!old.it_value.tv_nsec,120);
  C(timerfd_settime(t,0,&bad,0)<0&&errno==EINVAL,121);
  in.data.u64=UINT64_C(0x1122334455667788); C(epoll_ctl(ep,EPOLL_CTL_ADD,t,&in)==0,122);
  C(timerfd_settime(t,0,&once,&old)==0&&!old.it_value.tv_sec&&!old.it_value.tv_nsec,123);
  C(epoll_wait(ep,got,2,4000)==1&&got[0].events==EPOLLIN&&got[0].data.u64==in.data.u64,124);
  C(read(t,&v,8)==8&&v==1,125);
  C(timerfd_settime(t,0,&z,0)==0&&epoll_wait(ep,got,2,0)==0,126);
  C(epoll_wait(ep,got,0,0)<0&&errno==EINVAL,127);
  C(close(t)==0&&close(ep)==0,128);
  int p[2];C(pipe(p)==0&&write(p[1],"short",5)==5&&close(p[1])==0,129);
  errno=37;C(eventfd_read(p[0],&v)==-1&&errno==37&&close(p[0])==0,130);
  return 57;
}

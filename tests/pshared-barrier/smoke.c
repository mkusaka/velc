#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#include <errno.h>
#define ROUNDS 512
#define CROSSES 32
struct Share {
 pthread_barrier_t b;
 pthread_barrier_t cross[CROSSES];
 atomic_int serial_first,serial_second;
 int published[3];
};
static struct Share *shared;
static atomic_int private_serial;
static pthread_barrier_t private;
static void *local(void *arg){
 (void)arg;
 for(int i=0;i<64;i++){
  int r=pthread_barrier_wait(&private);
  if(r==PTHREAD_BARRIER_SERIAL_THREAD)atomic_fetch_add(&private_serial,1);
  else if(r!=0)return (void*)31;
 }
 return 0;
}
static int party(struct Share *p,int id){
 for(int n=1;n<=ROUNDS;n++){
  p->published[id]=n;
  int r=pthread_barrier_wait(&p->b);
  if(r==PTHREAD_BARRIER_SERIAL_THREAD)atomic_fetch_add(&p->serial_first,1);
  else if(r!=0)return 21;
  for(int j=0;j<3;j++)if(p->published[j]!=n)return 22;
  r=pthread_barrier_wait(&p->b);
  if(r==PTHREAD_BARRIER_SERIAL_THREAD)atomic_fetch_add(&p->serial_second,1);
  else if(r!=0)return 23;
 }
 return 0;
}
static void *worker(void *arg) {
 (void)arg;
 return party(shared,1)==0?0:(void*)24;
}
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
int main(void){
 _Static_assert(sizeof(pthread_barrier_t)==32 && _Alignof(pthread_barrier_t)==8,"ABI");
 K(pthread_barrier_init(&private,0,0)==EINVAL);
 K(pthread_barrier_init(&private,0,2)==0);
 pthread_t t;void *ret;
 K(pthread_create(&t,0,local,0)==0 && local(0)==0 && pthread_join(t,&ret)==0 && ret==0);
 K(private_serial==64 && pthread_barrier_destroy(&private)==0);
 int fd=memfd_create("velc-owned-barrier",MFD_CLOEXEC);
 K(fd>=0 && sizeof(struct Share)<4096 && ftruncate(fd,4096)==0);
 struct Share *a=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);
 struct Share *b=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);
 K(a!=MAP_FAILED && b!=MAP_FAILED && a!=b && close(fd)==0);
 shared=a;
 pthread_barrierattr_t atr;int attr=0;
 K(pthread_barrierattr_init(&atr)==0 && pthread_barrierattr_setpshared(&atr,PTHREAD_PROCESS_SHARED)==0 &&
   pthread_barrierattr_getpshared(&atr,&attr)==0 && attr==PTHREAD_PROCESS_SHARED);
 K(pthread_barrier_init(&a->b,&atr,1)==0 && pthread_barrier_wait(&a->b)==PTHREAD_BARRIER_SERIAL_THREAD &&
   pthread_barrier_destroy(&a->b)==0 && pthread_barrier_init(&a->b,&atr,3)==0);
 unsigned words[8];memcpy(words,&a->b,sizeof words);
 K(words[2]==0x80000002u);
 for(int i=0;i<CROSSES;i++)K(pthread_barrier_init(a->cross+i,&atr,2)==0);
 K(pthread_barrierattr_destroy(&atr)==0);
 pid_t child=fork();K(child>=0);
 if(child==0){
  if(munmap(a,4096)!=0)_exit(41);
  int e=party(b,2);if(e)_exit(e);
  for(int i=0;i<CROSSES;i++){
   int r=pthread_barrier_wait(b->cross+i);
   if(r!=0 && r!=PTHREAD_BARRIER_SERIAL_THREAD)_exit(42);
  }
  if(munmap(b,4096)!=0)_exit(43);
  _exit(0);
 }
 K(munmap(b,4096)==0);
 K(pthread_create(&t,0,worker,0)==0 && party(a,0)==0 && pthread_join(t,&ret)==0 && ret==0);
 for(int i=0;i<CROSSES;i++){
  int r=pthread_barrier_wait(a->cross+i);
  K((r==0 || r==PTHREAD_BARRIER_SERIAL_THREAD) && pthread_barrier_destroy(a->cross+i)==0);
 }
 int status;
 K(waitpid(child,&status,0)==child && status==0);
 // The last pthread_barrier_wait can release its peers before the child
 // records its serial return. Reap that participant before the totals.
 K(a->serial_first==ROUNDS && a->serial_second==ROUNDS);
 K(pthread_barrier_destroy(&a->b)==0);
 K(munmap(a,4096)==0);
 puts("private contention, shared different VAs, visibility/reuse, serial participant and destroy"); return 71;
}

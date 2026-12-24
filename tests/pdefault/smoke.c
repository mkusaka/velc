#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
static atomic_uint ready,go,done;
static const unsigned threads=4;
static void *setter(void *arg){
 uintptr_t n=(uintptr_t)arg;
 pthread_attr_t a;
 if(pthread_attr_init(&a)!=0 || pthread_attr_setstacksize(&a,n*65536)!=0 ||
    pthread_attr_setguardsize(&a,n*16384)!=0)return (void*)11;
 atomic_fetch_add_explicit(&ready,1,memory_order_release);
 while(!atomic_load_explicit(&go,memory_order_acquire)) {}
 for(unsigned r=0;r<100;r++){
  if(pthread_setattr_default_np(&a)!=0)return (void*)12;
 }
 atomic_fetch_add_explicit(&done,1,memory_order_release);
 return 0;
}
static int same(size_t s,size_t g) {
 pthread_attr_t a,b;
 size_t as,ag,bs,bg;
 return pthread_getattr_default_np(&a)==0 && pthread_attr_init(&b)==0 &&
 pthread_attr_getstacksize(&a,&as)==0 && pthread_attr_getguardsize(&a,&ag)==0 &&
 pthread_attr_getstacksize(&b,&bs)==0 && pthread_attr_getguardsize(&b,&bg)==0 &&
 as==s && ag==g && bs==s && bg==g && !memcmp(&a,&b,sizeof a);
}
static void *child_thread(void *arg){
 (void)arg;
 pthread_attr_t a;
 size_t s,g;
 if(pthread_getattr_np(pthread_self(),&a)!=0 ||
    pthread_attr_getstacksize(&a,&s)!=0 || pthread_attr_getguardsize(&a,&g)!=0 ||
    s<10*65536 || g!=10*16384)return (void*)13;
 return 0;
}
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
int main(void) {
 _Static_assert(sizeof(pthread_attr_t)==56 && _Alignof(pthread_attr_t)==8,"ABI");
 K(same(196608,8192));
 pthread_attr_t set,a;
 K(pthread_attr_init(&set)==0);
 K(pthread_attr_setstacksize(&set,6*65536)==0 && pthread_attr_setguardsize(&set,6*16384)==0);
 int e=ENXIO;errno=e;
 K(pthread_setattr_default_np(&set)==0 && errno==e && same(6*65536,6*16384));
 K(pthread_attr_setdetachstate(&set,PTHREAD_CREATE_DETACHED)==0);
 K(pthread_attr_setstacksize(&set,20*65536)==0);
 K(pthread_setattr_default_np(&set)==EINVAL && errno==e);
 K(same(6*65536,6*16384));
 pthread_t w[4];
 for(uintptr_t n=0;n<threads;n++)K(pthread_create(w+n,0,setter,(void*)(n+7))==0);
 while(atomic_load_explicit(&ready,memory_order_acquire)!=threads){}
 atomic_store_explicit(&go,1,memory_order_release);
 do {
  size_t s,g;
  K(pthread_getattr_default_np(&a)==0);
  K(pthread_attr_getstacksize(&a,&s)==0 && pthread_attr_getguardsize(&a,&g)==0);
  K(s>=6*65536 && s<=10*65536 && g*4==s);
 }while(atomic_load_explicit(&done,memory_order_acquire)!=threads);
 for(unsigned n=0;n<threads;n++){void *r=(void*)16;K(pthread_join(w[n],&r)==0 && r==0);}
 K(same(10*65536,10*16384));
 void *r=(void*)17;
 K(pthread_create(w,0,child_thread,0)==0 && pthread_join(w[0],&r)==0 && r==0);
 K(pthread_attr_init(&set)==0);
 K(pthread_attr_setstacksize(&set,16384)==0 && pthread_attr_setguardsize(&set,0)==0);
 K(pthread_setattr_default_np(&set)==0 && same(10*65536,10*16384));
 K(pthread_attr_setstacksize(&set,32*1024*1024)==0 && pthread_attr_setguardsize(&set,4*1024*1024)==0);
 K(pthread_setattr_default_np(&set)==0 && same(8*1024*1024,1024*1024));
 pid_t p=fork();K(p>=0);
 if(p==0)_exit(same(8*1024*1024,1024*1024)?0:18);
 int status;K(waitpid(p,&status,0)==p && status==0);
 puts("coherent default snapshot, rejection, caps, contention, native created stack and fork");
 return 70;
}

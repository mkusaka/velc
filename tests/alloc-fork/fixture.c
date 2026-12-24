#define _GNU_SOURCE
typedef unsigned atomic_uint;
#define atomic_load(p) __atomic_load_n((p),__ATOMIC_SEQ_CST)
#define atomic_store(p,x) __atomic_store_n((p),(x),__ATOMIC_SEQ_CST)
#define atomic_exchange(p,x) __atomic_exchange_n((p),(x),__ATOMIC_SEQ_CST)
#define atomic_fetch_add(p,x) __atomic_fetch_add((p),(x),__ATOMIC_SEQ_CST)
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdio.h>
#include <pthread.h>
#include <threads.h>
#include <unistd.h>
#include <sys/wait.h>
#include <string.h>
#include <errno.h>
#define W 4
#define HOLD 128
#define LARGE 11000
static atomic_uint ready,done,cycles;
static unsigned char *burst[LARGE],*record;
static int parent_calls,child_calls,prep_calls;
static void prepare(void){record=malloc(75);if(!record)_exit(102);memset(record,0x51,75);prep_calls++;}
static void post(void){if(!record||record[74]!=0x51)_exit(103);free(record);record=NULL;}
static void parent_cb(void){post();parent_calls++;}
static void child_cb(void){post();child_calls++;}
static void *worker(void *a){
 unsigned w=(uintptr_t)a;
 atomic_fetch_add(&ready,1);
 while(!atomic_load(&done)){
  unsigned char *p[HOLD];for(unsigned i=0;i<HOLD;i++){
   size_t n=((i+w)&3)?32:512;p[i]=malloc(n);if(!p[i])_exit(104);memset(p[i],(int)(i+w),n);
  }
  for(unsigned k=0;k<HOLD;k++){unsigned i=k^63, n=((i+w)&3)?32:512;
   if(p[i][n-1]!=(unsigned char)(i+w))_exit(105);
   free(p[i]);}
  atomic_fetch_add(&cycles,1);
 }
 return NULL;
}
static int child(unsigned k){
 if(child_calls!=1||parent_calls!=(int)k||prep_calls!=(int)(k+1))return 1;
 for(unsigned i=0;i<LARGE;i++){if(burst[i][31]!=(unsigned char)i)return 2;free(burst[i]);}
 for(unsigned i=0;i<1200;i++){size_t n=48+(i%16)*17;unsigned char*p=calloc(1,n);if(!p||p[0]||p[n-1])return 3;
   memset(p,0x62,n);unsigned char*q=realloc(p,n+5000);if(!q||q[n-1]!=0x62)return 4;free(q);}
 return 0;
}
int main(void){
 for(unsigned i=0;i<LARGE;i++){burst[i]=malloc(32);if(!burst[i])return 10;memset(burst[i],(int)(unsigned char)i,32);}
 if(pthread_atfork(prepare,parent_cb,child_cb))return 11;
 pthread_t th[W];for(unsigned i=0;i<W;i++)if(pthread_create(&th[i],NULL,worker,(void*)(uintptr_t)i))return 12;
 while(atomic_load(&ready)!=W||atomic_load(&cycles)<6)thrd_yield();
 for(unsigned k=0;k<16;k++){pid_t p=fork();if(p<0)return 13;if(!p)_exit(child(k));
  int st=-1;if(waitpid(p,&st,0)!=p||!WIFEXITED(st)||WEXITSTATUS(st)!=0)return 14;
  if(parent_calls!=(int)(k+1)||child_calls!=0||burst[k][31]!=(unsigned char)k)return 15;}
 atomic_store(&done,1);for(unsigned i=0;i<W;i++)if(pthread_join(th[i],NULL))return 16;
 for(unsigned i=0;i<LARGE;i++)free(burst[i]);
 puts("16 ordinary forks: 11000 live inherited slots, concurrent workers, allocating prepare/parent/child callbacks, child resize/free and parent independence");
 return 0;
}

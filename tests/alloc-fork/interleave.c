#define _GNU_SOURCE
typedef unsigned atomic_uint;
#define atomic_load(p) __atomic_load_n((p),__ATOMIC_SEQ_CST)
#define atomic_store(p,x) __atomic_store_n((p),(x),__ATOMIC_SEQ_CST)
#define atomic_exchange(p,x) __atomic_exchange_n((p),(x),__ATOMIC_SEQ_CST)
#define atomic_fetch_add(p,x) __atomic_fetch_add((p),(x),__ATOMIC_SEQ_CST)
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <pthread.h>
#include <threads.h>
#include <sys/wait.h>
#include <unistd.h>
// Diagnostic build only: no injected ABI names or callbacks in a release.
static atomic_uint enabled,held,blocked;
static _Thread_local int targeted;
void __test_alloc_class_acquired(void){
 if(!targeted||!atomic_exchange(&enabled,0))return;
 atomic_store(&held,1);
 while(!atomic_load(&blocked))thrd_yield();
}
void __test_fork_class_blocked(void){if(atomic_load(&held))atomic_store(&blocked,1);}
static void *worker(void *unused){
 (void)unused;targeted=1;atomic_store(&enabled,1);
 unsigned char *p=malloc(32);if(!p)return (void*)1;*(volatile unsigned char*)p=19;free(p);return NULL;
}
int main(void){
 pthread_t t;if(pthread_create(&t,NULL,worker,NULL))return 1;
 while(!atomic_load(&held))thrd_yield();
 pid_t p=fork();if(p<0)return 2;if(!p){unsigned char*q=malloc(32);if(!q||atomic_load(&blocked)!=1)_exit(5);
  *(volatile unsigned char*)q=17;free(q);_exit(0);}
 int st;void*ret=(void*)1;if(waitpid(p,&st,0)!=p||st||pthread_join(t,&ret)||ret||!atomic_load(&blocked))return 3;
 puts("fork observed a held allocator lock before taking its snapshot");return 0;
}

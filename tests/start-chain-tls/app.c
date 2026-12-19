#define _GNU_SOURCE
#include <pthread.h>
#include <link.h>
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
int anchor=17;
extern int depth0(void);
typedef int (*gate_t)(int,uintptr_t*);
typedef int (*seen_t)(int);
#include <dlfcn.h>
static gate_t gate[2];static seen_t seen[2];
#ifdef MAIN_TLS
static _Thread_local volatile int own=31;
#endif
struct result {uintptr_t a,b;int stamp,ok;};
static int phdr(struct dl_phdr_info*i,size_t n,void*arg){
 (void)n;
 unsigned*bits=arg;const char*s=i->dlpi_name;
 for(int j=0;j<3;++j) {
  const char*key=j==0?"libmt0.so":j==1?"libmt1.so":"libmt2.so";
  if(s&&strstr(s,key)){
#ifdef MAIN_TLS
   const unsigned base=2;
#else
   const unsigned base=1;
#endif
   if(i->dlpi_tls_modid!=(j==1?0:base+(j==2))) exit(36);
   *bits|=1u<<j;
  }
 }
 return 0;
}
static pthread_barrier_t all;
static void *run(void*p){struct result*r=p;
#ifdef MAIN_TLS
 if(own!=31)abort();own=r->stamp;
#endif
 if(gate[0](r->stamp,&r->a)||gate[1](r->stamp,&r->b)||r->a==r->b)abort();
 pthread_barrier_wait(&all);
 r->ok=seen[0](r->stamp)&&seen[1](r->stamp);
#ifdef MAIN_TLS
 r->ok=r->ok && own==r->stamp;
#endif
 return NULL;
}
int main(void){
 if(depth0()!=3) return 20;
 gate[0]=(gate_t)dlsym(RTLD_DEFAULT,"gate0"); gate[1]=(gate_t)dlsym(RTLD_DEFAULT,"gate2");
 seen[0]=(seen_t)dlsym(RTLD_DEFAULT,"seen0"); seen[1]=(seen_t)dlsym(RTLD_DEFAULT,"seen2");
 if(!gate[0]||!gate[1]||!seen[0]||!seen[1])return 21;
 unsigned bits=0;dl_iterate_phdr(phdr,&bits);if(bits!=7)return 22;
 pthread_t threads[6];struct result a[7]={0};if(pthread_barrier_init(&all,NULL,7))return 23;
 for(int j=0;j<7;++j)a[j].stamp=100+j;
 for(int j=0;j<6;++j)if(pthread_create(&threads[j],NULL,run,&a[j]))return 24;
 run(&a[6]);for(int j=0;j<6;++j)if(pthread_join(threads[j],NULL))return 25;
 for(int j=0;j<7;++j){if(!a[j].ok)return 26;for(int k=0;k<j;++k)
  if(a[j].a==a[k].a||a[j].b==a[k].b||a[j].a==a[k].b||a[j].b==a[k].a)return 27;}
 if(pthread_barrier_destroy(&all))return 28;
 puts("three libraries; two private GD modules; main plus six threads");return 0;
}

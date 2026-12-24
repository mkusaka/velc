#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
#include <errno.h>
#define N 24000
#define WORKERS 4
#define PER 2400
static void *p[N],*cross[WORKERS][PER];static pthread_barrier_t gate;
static unsigned size_for(unsigned i){static const unsigned sizes[]={16,32,48,63,96,127};return sizes[(i/4100)%6];}
static void *guarded(void *unused){
 (void)unused;
 for(unsigned pass=0;pass<5;pass++){
  for(unsigned i=0;i<N;i++){
   unsigned n=size_for(i);unsigned char *b=pass&1?calloc(1,n):malloc(n);if(!b||((uintptr_t)b&15))return (void*)1;
   if(pass&1)for(unsigned j=0;j<n;j++)if(b[j])return (void*)2;
   memset(b,(i+pass)%251,n);p[i]=b;
  }
  for(unsigned i=0;i<N;i+=11){
   unsigned n=size_for(i);unsigned char *b=realloc(p[i],n+333);if(!b)return (void*)3;
   for(unsigned k=0;k<n;k++)if(b[k]!=(i+pass)%251)return (void*)4;
   p[i]=b;
  }
  for(unsigned j=0;j<N;j++){unsigned i=(j*7919u)%N;unsigned n=size_for(i);unsigned char*b=p[i];if(b[n-1]!=(i+pass)%251)return (void*)5;free(b);p[i]=NULL;}
 }
 return NULL;
}
static void *transfer(void *arg){
 unsigned w=(uintptr_t)arg;
 for(unsigned round=0;round<8;round++){
  for(unsigned j=0;j<PER;j++){unsigned char *q=malloc(56);if(!q)_exit(10);memset(q,(j+w+round)%251,56);cross[w][j]=q;}
  pthread_barrier_wait(&gate);unsigned src=(w+1)%WORKERS;
  for(unsigned j=0;j<PER;j++){unsigned char*q=cross[src][j];if(q[55]!=(j+src+round)%251)_exit(11);free(q);}
  pthread_barrier_wait(&gate);
 }return NULL;
}
static int oom(void){
 struct rlimit l={32ul*1024*1024,32ul*1024*1024};if(setrlimit(RLIMIT_AS,&l))return 1;
 unsigned n=0;volatile size_t block=1048576;
 for(;n<96;n++){errno=0;unsigned char*b=malloc(block);if(!b){if(errno!=ENOMEM)return 2;break;}b[0]=77;p[n]=b;}
 if(!n||n==96)return 3;
 for(unsigned i=0;i<n;i++){if(*(unsigned char*)p[i]!=77)return 4;free(p[i]);}
 void*q=malloc(32);if(!q)return 5;free(q);return 0;
}
int main(void){
 void *mem=mmap(NULL,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(mem==MAP_FAILED||mprotect((char*)mem+4096,16384,PROT_READ|PROT_WRITE))return 1;
 pthread_attr_t att;pthread_t t;
 if(pthread_attr_init(&att)||pthread_attr_setstack(&att,(char*)mem+4096,16384)||pthread_create(&t,&att,guarded,NULL))return 2;
 void*r=(void*)99;if(pthread_join(t,&r)||r||pthread_attr_destroy(&att)||munmap(mem,24576))return 3;
 pthread_t w[WORKERS];if(pthread_barrier_init(&gate,NULL,WORKERS))return 4;
 for(unsigned i=0;i<WORKERS;i++)if(pthread_create(w+i,NULL,transfer,(void*)(uintptr_t)i))return 5;
 for(unsigned i=0;i<WORKERS;i++)if(pthread_join(w[i],&r)||r)return 6;
 if(pthread_barrier_destroy(&gate))return 7;
 pid_t z=fork();if(z<0)return 8;if(!z)_exit(oom());
 int st;if(waitpid(z,&st,0)!=z||st)return 9;
 puts("120000 guarded burst lifetimes; 76800 cross-thread frees; constrained child ENOMEM and reuse");return 0;
}

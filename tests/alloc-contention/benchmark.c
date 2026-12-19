#define _GNU_SOURCE
#include <stdio.h>
#include <pthread.h>
#include <stdint.h>
#include <time.h>
#include <stdlib.h>
#include <string.h>
static pthread_barrier_t gate;
static int slots, rounds, mode;
static uint64_t sums[16];
static void *worker(void *arg){
 unsigned id=(uintptr_t)arg;uint64_t v=0;
 pthread_barrier_wait(&gate);
 for(int r=0;r<rounds;r++){void*p[64];size_t sz[64];
  for(int j=0;j<slots;j++){size_t n=mode==0?32:mode==1?512:(size_t)(16u<<((id+j+(unsigned)r)%6));
    unsigned char*q=malloc(n);if(!q)abort(); q[0]=(unsigned char)(r+j+id);q[n-1]=(unsigned char)(r+3*j);p[j]=q;sz[j]=n;}
  for(int j=slots-1;j>=0;j--){unsigned char*q=p[j];v+=q[0]+(unsigned)q[sz[j]-1];free(q);}
 }sums[id]=v;return NULL;
}
static uint64_t nanos(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;}
int main(int n,char**v){if(n!=5)return 2;int workers=atoi(v[1]);slots=atoi(v[2]);mode=atoi(v[3]);rounds=atoi(v[4]);if(workers<1||workers>8||slots<1||slots>64||rounds<1)return 3;
 pthread_t t[16];if(pthread_barrier_init(&gate,NULL,workers+1))return 4;
 for(int i=0;i<workers;i++)if(pthread_create(t+i,NULL,worker,(void*)(uintptr_t)i))return 5;
 uint64_t a=nanos();pthread_barrier_wait(&gate);for(int i=0;i<workers;i++)if(pthread_join(t[i],NULL))return 6;
 uint64_t b=nanos(),sum=0;for(int i=0;i<workers;i++)sum+=sums[i];printf("%llu %llu\n",(unsigned long long)(b-a),(unsigned long long)sum);return 0;}

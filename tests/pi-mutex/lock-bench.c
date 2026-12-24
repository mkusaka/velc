#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>
#include <stdlib.h>
static uint64_t now(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC,&t))return 0;return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;}
int main(int n,char**v){if(n!=2)return 1;static pthread_mutex_t m;pthread_mutexattr_t a;unsigned mode=(unsigned)atoi(v[1]);int kind=mode%3,robust=mode>=3;if(n!=2)return 1;
 if(pthread_mutexattr_init(&a)||pthread_mutexattr_settype(&a,kind)||pthread_mutexattr_setrobust(&a,robust)||pthread_mutex_init(&m,&a)||pthread_mutexattr_destroy(&a))return 1;
 unsigned s=0;unsigned long start=now();for(unsigned i=0;i<200000;i++){if(pthread_mutex_lock(&m))return 2;if(kind==PTHREAD_MUTEX_RECURSIVE && (pthread_mutex_lock(&m)||pthread_mutex_unlock(&m)))return 3;s+=i;if(pthread_mutex_unlock(&m))return 4;}unsigned long stop=now();
 printf("%u %u %lu\n",mode,s,stop-start);return pthread_mutex_destroy(&m)!=0;}

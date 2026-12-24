#define _GNU_SOURCE
#include <stdlib.h>
#include <stdio.h>
#include <stdint.h>
#include <time.h>
static uint64_t ns(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC_RAW,&t))exit(4);return (uint64_t)t.tv_sec*1000000000ull+t.tv_nsec;}
int main(int argc,char **argv){
 if(argc!=2)return 2;
 size_t n=strtoul(argv[1],0,10), m=n+n/2;
 unsigned trials=n<4096?513:5,moves=0;
 uint64_t times[513],digest=0;
 for(unsigned k=0;k<trials;k++){
  unsigned char *p=malloc(n),*guard=malloc(n);
  if(!p||!guard)return 3;
  uint64_t expected=14695981039346656037ull,h=expected;
  for(size_t i=0;i<n;i++){unsigned char v=(unsigned char)(i^(i>>12)^k);p[i]=v;expected=(expected^v)*1099511628211ull;}
  *(volatile unsigned char*)guard=1;
  uintptr_t old=(uintptr_t)p;
  uint64_t x=ns();unsigned char *q=realloc(p,m);uint64_t end=ns();
  if(!q||end<x)return 5;
  for(size_t i=0;i<n;i++)h=(h^q[i])*1099511628211ull;
  if(h!=expected||*(volatile unsigned char*)guard!=1)return 6;
  digest+=h;moves+=(uintptr_t)q!=old;
  uint64_t t=end-x;unsigned j=k;while(j&&t<times[j-1]){times[j]=times[j-1];j--;}times[j]=t;
  free(q);free(guard);
 }
 printf("%llu %u %llu\n",(unsigned long long)times[trials/2],moves,(unsigned long long)digest);
}

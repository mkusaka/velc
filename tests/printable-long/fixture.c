#define _XOPEN_SOURCE 700
#include <assert.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static const char digits[]="./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
static uint64_t hash=UINT64_C(0xcbf29ce484222325);static unsigned rows;
static void mix(unsigned x){hash^=x;hash*=UINT64_C(1099511628211);}
static long signed32(uint32_t x){return x<=INT32_MAX?(long)x:(long)x-(1L<<32);}
static void encode(uint32_t n,char z[7]){
 unsigned p=0;while(n){z[p++]=digits[n%64];n/=64;}z[p]=0;
}
static long decode(const char *s){
 uint64_t n=0,w=1;for(unsigned i=0;i<6 && s[i]!=0;++i){unsigned j=0;for(;j<64&&digits[j]!=s[i];++j){}
 if(j==64){break;}
 n+=w*j;w*=64;}return signed32((uint32_t)n);
}
int main(void){
 char z[7],s[8];char *shared=l64a(0);assert(shared&&!*shared);
 uint32_t x=0x9812345U;
 for(unsigned i=0;i<100096;++i){
  uint32_t n=i<96?(i%3==0?(1U<<(i/3)):i%3==1?(1U<<(i/3))-1:(1U<<(i/3))+1):x;
  x=x*1664525U+1013904223U;
  long a=(i%3==0)?signed32(n):(i%3==1)?(long)n+3L*(1L<<32):(long)n-2L*(1L<<32);
  encode(n,z);errno=47;char *p=l64a(a);assert(p==shared&&!strcmp(p,z)&&errno==47);
  errno=73;assert(a64l(p)==signed32(n)&&errno==73);for(unsigned k=0;z[k];++k)mix((unsigned char)z[k]);++rows;
 }
 for(unsigned k=0;k<6;++k)for(unsigned c=0;c<256;++c){
  memcpy(s,"/Az0zZz",8);s[k]=(char)c;long r=decode(s);errno=59;long n=a64l(s);
  assert(n==r&&errno==59);mix((uint32_t)n);++rows;
 }
 for(unsigned i=0;i<64;++i){memcpy(s,"...../.",8);s[5]=digits[i];long n=a64l(s);assert(n==signed32(((uint32_t)i&3U)<<30));mix((uint32_t)n);++rows;}
 assert(rows==101696);printf("printable-long %u %016llx\n",rows,(unsigned long long)hash);return 0;
}

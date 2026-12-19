#define _GNU_SOURCE
#include <malloc.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdio.h>
#include <errno.h>
#include <unistd.h>
#include <string.h>
static unsigned seq;
static uint64_t digest=0xcbf29ce484222325ULL;
static void mix(uint64_t v){digest=(digest^v)*0x100000001b3ULL;}
static int one(size_t a,size_t n,int page){
 errno=EDOM;unsigned char *p=page?valloc(n):memalign(a,n);int e=errno;
 mix((unsigned char)!!p);mix((unsigned)e);seq++;
 if(!p){ /* bounded valid requests never exceed 1MiB; deliberately invalid huge requests may fail. */
  if(e!=EINVAL&&e!=ENOMEM)return 1;
  return 0;
 }
 size_t alignment=page?(size_t)getpagesize():(a<16?16:a);
 if(!alignment||(uintptr_t)p%alignment||malloc_usable_size(p)!=n||n>1048576)return 2;
 if(n){p[0]=(unsigned char)seq;p[n-1]=59;mix(p[0]);mix(p[n-1]);}
 free(p);return 0;
}
int main(void){
 static const size_t a[]={0,1,2,3,4,7,8,15,16,24,32,63,64,128,255,256,511,512,1024,2048,4096,8192,32768,65536,131072,((size_t)1<<35),((size_t)1<<36),SIZE_MAX};
 static const size_t edge[]={SIZE_MAX,SIZE_MAX-1,SIZE_MAX/2,SIZE_MAX/2-4096};
 for(size_t j=0;j<sizeof(a)/sizeof(a[0]);j++){
  for(size_t n=0;n<533;n++){if(one(a[j],n,0))return 3;}
  for(size_t k=0;k<sizeof(edge)/sizeof(edge[0]);k++)if(one(a[j],edge[k],0))return 4;
 }
 for(size_t n=0;n<511;n++)if(one(0,n,1))return 5;
 for(size_t k=0;k<sizeof(edge)/sizeof(edge[0]);k++)if(one(0,edge[k],1))return 6;
 printf("%u %016llx\n",seq,(unsigned long long)digest);return 0;
}

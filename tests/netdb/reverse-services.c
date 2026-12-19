#define _GNU_SOURCE
#include <netdb.h>
#include <sys/socket.h>
#include <arpa/inet.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/mman.h>
static long call3(long n,long a,long b,long c){
 register long d __asm__("r10")=0,e __asm__("r8")=0,f __asm__("r9")=0; long r;__asm__ volatile("syscall":"=a"(r):"a"(n),"D"(a),"S"(b),"d"(c),"r"(d),"r"(e),"r"(f):"rcx","r11","memory");return r;
}
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
static int sandbox(void){
 const struct F f[]={{0x20,0,0,0},{0x35,0,2,41},{0x35,1,0,56},{0x06,0,0,0x80000000},{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 return call3(157,38,1,0)||call3(317,1,0,(long)&p);
}
static const char *hosts,*services;
static int opens, bad_open, fail_open, fail_alloc;
void *__real_malloc(size_t);
void *__real_calloc(size_t,size_t);
void *__wrap_malloc(size_t n){return fail_alloc?NULL:__real_malloc(n);}
void *__wrap_calloc(size_t n,size_t s){return fail_alloc?NULL:__real_calloc(n,s);}
static const char *path(const char *p){
 ++opens;
 if(fail_open){errno=EIO;return NULL;}
 if(!strcmp(p,"/etc/hosts"))return hosts;
 if(!strcmp(p,"/etc/services"))return services;
 ++bad_open; errno=EACCES;return NULL;
}
int __real_open(const char *,int,...);
int __wrap_open(const char *p,int flags,...){
 const char *q=path(p);return q?__real_open(q,flags): -1;
}
FILE *__real___fopen_rb_ca(const char *,FILE *,void *,size_t) __attribute__((weak));
FILE *__wrap___fopen_rb_ca(const char *p,FILE *f,void *b,size_t n){
 const char *q=path(p);return q?__real___fopen_rb_ca(q,f,b,n):NULL;
}
static void assert_(int c,int n){if(!c){fprintf(stderr,"fixture assertion %d\n",n);exit(n);}}
int main(int argc,char **argv){
 assert_(argc==2,41);services=argv[1];assert_(!sandbox(),42);
 static const struct { unsigned short port; unsigned char udp; } cases[]={
  {401,0},{402,1},{403,0},{404,0},{405,0},{406,0},{407,0},{408,0},
  {65535,0},{0,0},{415,1},{412,0},{413,0},{414,0},{416,0},{417,0},
  {0,1},{418,0},{65535,1}
 };
 for(unsigned i=1;i<=sizeof cases/sizeof cases[0];i++){
  struct sockaddr_in a={.sin_family=AF_INET};
  a.sin_port=htons(cases[i-1].port);
  unsigned char *region=mmap(0,12288,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
  assert_(region!=MAP_FAILED&&!mprotect(region+4096,4096,PROT_READ|PROT_WRITE),45);
  char *out=(char *)(region+8192-256);
  memset(out-8,0xa5,264);
  int rc=getnameinfo((struct sockaddr*)&a,sizeof a,0,0,out,256,NI_NUMERICHOST|(cases[i-1].udp?NI_DGRAM:0));
  assert_(!rc,43);assert_(!bad_open&&opens==(int)i,44);
  for(unsigned j=0;j<8;j++)assert_(((unsigned char *)out)[(int)j-8]==0xa5,45);
  printf("%u:%zu:",i,strlen(out));
  for(unsigned j=0;out[j];j++)printf("%02x",(unsigned char)out[j]);
  assert_(!munmap(region,12288),46);
  puts("");
 }
}

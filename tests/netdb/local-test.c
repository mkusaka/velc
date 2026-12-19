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
static long call3(long n,long a,long b,long c){
 register long d __asm__("r10")=0,e __asm__("r8")=0,f __asm__("r9")=0; long r;__asm__ volatile("syscall":"=a"(r):"a"(n),"D"(a),"S"(b),"d"(c),"r"(d),"r"(e),"r"(f):"rcx","r11","memory");return r;
}
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
static int sandbox(void){
 const struct F f[]={{0x20,0,0,0},{0x35,0,2,41},{0x35,1,0,56},{0x06,0,0,0x50065},{0x06,0,0,0x7fff0000}};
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
static void r(const char *name,const char *service,int family,int ty,int proto,int flags){
 struct addrinfo hints={.ai_family=family,.ai_socktype=ty,.ai_protocol=proto,.ai_flags=flags},*a=0;
 int rc=getaddrinfo(name,service,&hints,&a);
 printf("A %s %s %d %d %d %d = %d:",name?name:"-",service?service:"-",family,ty,proto,flags,rc);
 if(rc){assert_(!a,20);puts("");return;}
 for(struct addrinfo *q=a;q;q=q->ai_next){
  char h[64],s[12];
  assert_(getnameinfo(q->ai_addr,q->ai_addrlen,h,sizeof h,s,sizeof s,NI_NUMERICHOST|NI_NUMERICSERV)==0,23);
  printf(" %d,%d,%d,%u,%s,%s,%s",q->ai_family,q->ai_socktype,q->ai_protocol,q->ai_addrlen,h,s,q->ai_canonname?q->ai_canonname:"-");
 }
 puts("");
 if(a->ai_next){struct addrinfo *tail=a->ai_next;a->ai_next=0;freeaddrinfo(a);freeaddrinfo(tail);}else freeaddrinfo(a);
}
static void rev(const char *ip,unsigned port,int flags,unsigned hostsz,unsigned servsz){
 char h[64]={0},s[32]={0};
 struct sockaddr_in a={.sin_family=AF_INET,.sin_port=htons(port)};
 assert_(inet_pton(AF_INET,ip,&a.sin_addr)==1,24);
 int rc=getnameinfo((struct sockaddr*)&a,sizeof a,h,hostsz,s,servsz,flags);
 printf("N %s %u %d %u %u = %d: %s %s\n",ip,port,flags,hostsz,servsz,rc,h,s);
}
int main(int argc,char **argv){
 assert_(argc>=3,41);hosts=argv[1];services=argv[2];
 assert_(!sandbox(),42);
 r("192.0.2.77","102",AF_INET,0,0,0);
 r("name.invalid","velc-srv",0,0,0,AI_NUMERICHOST|AI_NUMERICSERV);
 rev("192.0.2.77",102,NI_NUMERICHOST|NI_NUMERICSERV,64,32);
 assert_(!opens,43);
 r("first-alias","velc-srv",AF_INET,0,0,AI_CANONNAME);
 r("first-alias","other-alias",AF_INET,SOCK_DGRAM,0,0);
 r("first-alias","other-alias",AF_INET,SOCK_STREAM,0,0);
 r("first-alias",NULL,AF_INET6,SOCK_DGRAM,0,AI_V4MAPPED);
 r("v6-local","700",AF_INET6,0,0,0);
 r("first-alias","nonexistent",AF_INET,0,0,0);
 r(NULL,"velc-srv",AF_INET,0,0,AI_PASSIVE);
 r("192.0.2.34","velc-srv",AF_INET,0,0,0);
 r("many-local","50",AF_INET,0,0,0);
 rev("192.0.2.34",401,NI_NAMEREQD,64,32);
 rev("192.0.2.34",402,NI_NAMEREQD|NI_DGRAM,64,32);
 rev("192.0.2.34",402,NI_NAMEREQD,64,32);
 rev("192.0.2.34",401,NI_NUMERICHOST,64,32);
 rev("192.0.2.34",401,NI_NAMEREQD,2,32);
 rev("192.0.2.34",401,NI_NAMEREQD,64,2);
 fail_alloc=1;r("first-alias","velc-srv",AF_INET,0,0,0);fail_alloc=0;
 fail_open=1;r("first-alias","velc-srv",AF_INET,0,0,0);fail_open=0;
 if(argc>3){
   struct addrinfo *a=0;
   assert_(getaddrinfo("miss.invalid","44",0,&a)==EAI_FAIL&&!a,44);
   assert_(getaddrinfo("miss.invalid","44",&(struct addrinfo){.ai_flags=AI_NUMERICHOST},&a)==EAI_NONAME&&!a,45);
   struct sockaddr_in sa={.sin_family=AF_INET,.sin_port=htons(12)};
   char name[32];
   assert_(getnameinfo((struct sockaddr*)&sa,sizeof sa,name,sizeof name,0,0,NI_NAMEREQD)==EAI_NONAME,46);
   assert_(getnameinfo((struct sockaddr*)&sa,sizeof sa,name,sizeof name,0,0,0)==EAI_FAIL,47);
 }
 assert_(!bad_open,48);
}

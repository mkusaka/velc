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
#include <sys/prctl.h>
#include <sys/syscall.h>
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
/* The socket calls have successive numbers from socket on. They fail with ENETUNREACH. */
#ifdef __aarch64__
#define LAST SYS_recvmsg
#else
#define LAST SYS_getsockopt
#endif
static int sandbox(void){
 const struct F f[]={{0x20,0,0,0},{0x35,0,2,SYS_socket},{0x35,1,0,LAST+1},{0x06,0,0,0x50065},{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 return prctl(PR_SET_NO_NEW_PRIVS,1,0,0,0)||syscall(SYS_seccomp,1,0,&p);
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
 if(!strcmp(p,"/etc/resolv.conf")){errno=ENOENT;return NULL;}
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
 assert_(argc==3,41);hosts=argv[1];services=argv[2];
 assert_(!sandbox(),42);
 r("192.0.2.77","102",AF_INET,0,0,0);
 r("name.invalid","velc-srv",0,0,0,AI_NUMERICHOST|AI_NUMERICSERV);
 const int numeric=AI_NUMERICHOST|AI_NUMERICSERV;
 r("256.1.2.3","443",0,SOCK_STREAM,0,numeric);
 r("name.invalid","443",0,SOCK_STREAM,0,numeric);
 r("192.0.2.77","443",AF_INET6,0,0,numeric|AI_V4MAPPED|AI_CANONNAME);
 r("192.0.2.77","443",AF_INET6,0,0,numeric);
 r("fe80::1%1","443",AF_INET6,0,0,numeric);
 r("fe80::1%4294967296","443",AF_INET6,0,0,numeric);
 r(NULL,"443",AF_INET6,0,0,numeric|AI_PASSIVE);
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
 /* Unknown names go to the server on this host, which the filter refuses. */
 r("miss.invalid","44",0,0,0,0);
 r("miss.invalid","44",AF_INET,SOCK_STREAM,0,0);
 r("miss.invalid","44",0,0,0,AI_NUMERICHOST);
 rev("0.0.0.0",12,NI_NAMEREQD,32,0);
 rev("0.0.0.0",12,0,32,0);
 assert_(!bad_open,48);
}

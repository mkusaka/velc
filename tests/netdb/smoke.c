#define _GNU_SOURCE
#include <netdb.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <arpa/inet.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include "../observe.h"
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owner(const void *p,const char *name){
 Dl_info d;struct stat a,b;return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(name,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
#ifdef __aarch64__
#define LAST_SOCKET SYS_recvmsg
static long call3(long n,long a,long b,long c){
 return syscall(n,a,b,c,0L,0L,0L);
}
#else
#define LAST_SOCKET SYS_getsockopt
static long call3(long n,long a,long b,long c){
 register long d __asm__("r10")=0,e __asm__("r8")=0,f __asm__("r9")=0; long r;__asm__ volatile("syscall":"=a"(r):"a"(n),"D"(a),"S"(b),"d"(c),"r"(d),"r"(e),"r"(f):"rcx","r11","memory");return r;
}
#endif
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
static int sandbox(void){
 const struct F f[]={{0x20,0,0,0},{0x35,0,2,SYS_socket},{0x35,1,0,LAST_SOCKET+1},{0x06,0,0,0x50065},{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 // Deny the socket syscall range on this target.
 return call3(SYS_prctl,38,1,0)||call3(SYS_seccomp,1,0,(long)&p);
}
static int fail_alloc;
void *__real_malloc(size_t);
void *__real_calloc(size_t,size_t);
void *__wrap_malloc(size_t n){return fail_alloc?NULL:__real_malloc(n);}
void *__wrap_calloc(size_t n,size_t s){return fail_alloc?NULL:__real_calloc(n,s);}
static void r(const char *host,const char *port,int af,int ty,int proto,int flags){
 struct addrinfo hints={.ai_flags=flags,.ai_family=af,.ai_socktype=ty,.ai_protocol=proto};
 struct addrinfo *sentinel=(struct addrinfo *)(uintptr_t)8,*out=sentinel;
 int e=getaddrinfo(host,port,&hints,&out);
 printf("%s/%s/%d/%d/%d/%x:%d",host?host:"-",port?port:"-",af,ty,proto,flags,e);
 if(e){printf(":%d\n",out==sentinel);return;}
 for(struct addrinfo *q=out;q;q=q->ai_next){
  char h[90],p[8];
  int got=getnameinfo(q->ai_addr,q->ai_addrlen,h,sizeof h,p,sizeof p,NI_NUMERICHOST|NI_NUMERICSERV|NI_NUMERICSCOPE);
  printf(";%d,%d,%d,%d,%u,%s,%s,%s,%d",q->ai_flags,q->ai_family,q->ai_socktype,q->ai_protocol,q->ai_addrlen,h,p,q->ai_canonname?q->ai_canonname:"-",got);
 }
 puts("");
 if(out&&out->ai_next){struct addrinfo *tail=out->ai_next;out->ai_next=NULL;freeaddrinfo(out);freeaddrinfo(tail);}else freeaddrinfo(out);
}
int main(int argc,char **argv){
 (void)argv;
 if(sandbox())return 31;
 const int flags=AI_NUMERICHOST|AI_NUMERICSERV;
#ifdef OWNER
 if(argc!=2||!owner((const void*)getaddrinfo,argv[1])||!owner((const void*)freeaddrinfo,argv[1])||
    !owner((const void*)getnameinfo,argv[1])||!owner((const void*)gai_strerror,argv[1]))return 34;
#else
 if(argc>1){
   struct addrinfo hints={.ai_family=AF_UNSPEC};struct addrinfo *p=NULL;
   hints.ai_flags=AI_NUMERICHOST;
   if(getaddrinfo("never.lookup.invalid","80",&hints,&p)!=EAI_NONAME||p)return 32;
   hints.ai_flags=AI_ADDRCONFIG;
   SEE(getaddrinfo("192.0.2.2","80",&hints,&p));SEE(!!p);
   if(p)freeaddrinfo(p);
   return 0;
 }
#endif
 r(NULL,NULL,0,0,0,flags);r(NULL,"0",0,0,0,flags);r(NULL,"65535",0,0,0,flags|AI_PASSIVE);
 r(NULL,"80",AF_INET6,SOCK_STREAM,0,flags|AI_V4MAPPED);
 r(NULL,"80",AF_INET6,SOCK_STREAM,0,flags|AI_V4MAPPED|AI_ALL);
 r("192.0.2.9","443",0,0,0,flags);r("127.1","+22",AF_INET,SOCK_DGRAM,0,flags|AI_CANONNAME);
 r("0x7f000001",NULL,AF_INET,0,17,flags);r("010.0.0.1","-0",AF_INET,0,6,flags);
 r("2001:db8::4",NULL,AF_INET6,SOCK_STREAM,0,flags);r("fe80::1%4294967295","0002",AF_INET6,0,0,flags);
 r("::ffff:192.0.2.9","71",AF_INET6,0,0,flags);r("192.0.2.9","12",AF_INET6,0,0,flags|AI_V4MAPPED);
 r("192.0.2.9",NULL,AF_INET6,0,0,flags);r("2001:db8::3","0",AF_INET,0,0,flags);
 r("203.0.113.1","65536",0,0,0,flags);r("203.0.113.1","named",0,0,0,flags);
 r("invalid.invalid","0",0,0,0,flags);r("::1","",0,0,0,flags);
 r("::1","0",999,0,0,flags);r("::1","0",0,0,0,0x2000);
 r("::1","0",0,SOCK_STREAM,17,flags);r("::1",NULL,0,99,155,flags);
 #ifndef OWNER
 fail_alloc=1;r("192.0.2.9","1",0,0,0,flags);fail_alloc=0;
 #endif
 struct sockaddr_in v4={.sin_family=AF_INET,.sin_port=htons(22)};
 inet_pton(AF_INET,"192.0.2.1",&v4.sin_addr);
 char node[32],serv[12];memset(node,'!',sizeof node);memset(serv,'!',sizeof serv);
 int n=getnameinfo((struct sockaddr*)&v4,sizeof v4,node,4,serv,sizeof serv,NI_NUMERICHOST|NI_NUMERICSERV);
 printf("host-overflow:%d:%c:%c\n",n,node[0],serv[0]);
 n=getnameinfo((struct sockaddr*)&v4,sizeof v4,node,sizeof node,serv,1,NI_NUMERICHOST|NI_NUMERICSERV);
 printf("service-overflow:%d:%s:%c:%c\n",n,node,node[10],serv[0]);
 printf("short-address:%d\n",getnameinfo((struct sockaddr*)&v4,2,node,sizeof node,serv,sizeof serv,NI_NUMERICHOST|NI_NUMERICSERV));
 printf("both-null:%d\n",getnameinfo((struct sockaddr*)&v4,sizeof v4,NULL,0,NULL,0,0));
 for(int i=-13;i<=1;i++)printf("error:%d:%s\n",i,gai_strerror(i));
}

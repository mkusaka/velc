#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <netdb.h>
#include <netinet/in.h>
extern char *INET_rresolve(struct sockaddr_in *, int, uint32_t);
extern struct netent *__real_getnetbyaddr(uint32_t,int);
extern int __real_getnameinfo(const struct sockaddr *,socklen_t,char *,socklen_t,char *,socklen_t,int);
static unsigned lookups, numerics;
static uint32_t expected;
struct netent *__wrap_getnetbyaddr(uint32_t net,int type) {
 if (net!=expected||type!=AF_INET) _Exit(60);
 ++lookups;
 struct netent *r=__real_getnetbyaddr(net,type);
 if(r||errno!=EBUSY) _Exit(61);
 return r;
}
int __wrap_getnameinfo(const struct sockaddr *a,socklen_t n,char *h,socklen_t hn,char *s,socklen_t sn,int f){
 if(!(f&NI_NUMERICHOST)||!(f&NI_NUMERICSERV)||a->sa_family!=AF_INET) _Exit(62);
 ++numerics;
 return __real_getnameinfo(a,n,h,hn,s,sn,f);
}
int *bb_errno;
const char bb_msg_memory_exhausted[]="fixture OOM";
_Noreturn void bb_simple_error_msg_and_die(const char *s) {(void)s; _Exit(64);}
_Noreturn void bb_error_msg_and_die(const char *s,...) {(void)s; _Exit(63);}
struct sf {uint16_t code;uint8_t jt,jf;uint32_t k;};
struct fp {unsigned short len; struct sf *filter;};
#define DENY(x) {0x15,0,1,SYS_##x},{0x06,0,0,0x00030000}
static int forbid(void){
 struct sf f[]={{0x20,0,0,0},DENY(open),DENY(openat),DENY(openat2),DENY(creat),DENY(socket),DENY(socketpair),DENY(connect),DENY(sendto),DENY(sendmsg),DENY(sendmmsg),DENY(execve),DENY(execveat),DENY(io_uring_setup),{0x06,0,0,0x7fff0000}};
 struct fp p={(unsigned short)(sizeof(f)/sizeof(f[0])),f};
 return syscall(SYS_prctl,38,1,0,0,0)==0&&syscall(SYS_seccomp,1,0,&p)==0;
}
int main(void){
 if (!forbid())return 77;
 bb_errno=&errno;
 const char *values[]={"192.0.2.0","198.51.100.0","203.0.113.0"};
 uint32_t net[]={0xc0000200,0xc6336400,0xcb007100};
 for(unsigned i=0;i<3;i++){
  struct sockaddr_in a={.sin_family=AF_INET,.sin_addr={htonl(net[i])}};
  expected=net[i];errno=EBUSY;
  char *initial=INET_rresolve(&a,0,htonl(0xffffff00));
  if(!initial||strcmp(initial,values[i])||lookups!=i+1||numerics!=i+1) return 1;
  initial[0]='?'; /* Returned string and cached string must have different storage. */
  for(unsigned k=0;k<3;k++){
   char *cache=INET_rresolve(&a,0,htonl(0xffffff00));
   if(!cache||initial==cache||strcmp(cache,values[i])||lookups!=i+1||numerics!=i+1) return 2;
   free(cache);
  }
  free(initial);
 }
 puts("3 synthetic network-number misses, 3 actual numeric fallbacks, 9 cache hits");
 return 0;
}

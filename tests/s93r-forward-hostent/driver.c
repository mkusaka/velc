#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

extern const char *fixture_hosts;
extern int fixture_open_failure;

#ifdef PINNED
extern FILE *__real___fopen_rb_ca(const char *,FILE *,unsigned char *,size_t);
FILE *__wrap___fopen_rb_ca(const char *path,FILE *f,unsigned char *bytes,size_t n)
{
    if(!fixture_hosts||strcmp(path,"/etc/hosts"))_Exit(96);
    if(fixture_open_failure){errno=EIO;return NULL;}
    return __real___fopen_rb_ca(fixture_hosts,f,bytes,n);
}
int __wrap___get_resolv_conf(void *unused,char *search,size_t cap)
{
    (void)unused;(void)search;(void)cap;
    _Exit(97); /* No ambient DNS configuration, even on unexpected fallback. */
}
#else
/* velc reads the file without a stream. */
extern int __real___velc_open_plain(const char *,int,unsigned);
int __wrap___velc_open_plain(const char *path,int flags,unsigned mode)
{
    /* No ambient DNS configuration, even on unexpected fallback. */
    if(!fixture_hosts||strcmp(path,"/etc/hosts")||flags!=O_CLOEXEC)_Exit(96);
    if(fixture_open_failure){errno=EIO;return -1;}
    return __real___velc_open_plain(fixture_hosts,flags,mode);
}
#endif
int adapter(const char *name,int family,struct hostent *h,char *buf,size_t cap,struct hostent **out,int *err)
{
    return family==AF_INET && strcmp(name,"alias.fixture") ? gethostbyname_r(name,h,buf,cap,out,err)
                           : gethostbyname2_r(name,family,h,buf,cap,out,err);
}

struct bpf{uint16_t code;uint8_t jt,jf;uint32_t k;};
struct prog{unsigned short len;struct bpf *filter;};
#define DENY(x) {0x15,0,1,x},{0x06,0,0,0x00030000}
int no_network(void)
{
    struct bpf f[]={
        {0x20,0,0,0},DENY(SYS_socket),DENY(SYS_connect),DENY(SYS_sendto),DENY(SYS_sendmsg),
        DENY(SYS_sendmmsg),{0x06,0,0,0x7fff0000}
    };
    struct prog p={(unsigned short)(sizeof(f)/sizeof(f[0])),f};
    return syscall(SYS_prctl,38,1,0,0,0)==0&&syscall(SYS_seccomp,1,0,&p)==0;
}

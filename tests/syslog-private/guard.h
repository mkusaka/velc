#ifndef VELC_TEST_SYSLOG_GUARD_H
#define VELC_TEST_SYSLOG_GUARD_H
#include <stdint.h>
#include <sys/syscall.h>
#include <unistd.h>
struct bpf {uint16_t code; uint8_t jt,jf; uint32_t k;};
struct prog {unsigned short len; struct bpf *filter;};
#define DENY(x) {0x15,0,1,x},{0x06,0,0,0x00030000}
static int sandbox_transport(void){
    struct bpf f[]={
        {0x20,0,0,0},
        DENY(SYS_socket),DENY(SYS_connect),DENY(SYS_sendto),DENY(SYS_sendmsg),
        DENY(SYS_open),DENY(SYS_openat),DENY(SYS_openat2),DENY(SYS_creat),
        {0x06,0,0,0x7fff0000}
    };
    struct prog p={(unsigned short)(sizeof(f)/sizeof(f[0])),f};
    return syscall(SYS_prctl,38,1,0,0,0)==0 && syscall(SYS_seccomp,1,0,&p)==0;
}
#endif

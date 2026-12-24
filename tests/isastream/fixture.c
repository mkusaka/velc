#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stropts.h>
#include <sys/syscall.h>
#include <unistd.h>
/* Linux x86-64 BPF over seccomp_data. Kernel policy otherwise unchanged. */
struct sf { uint16_t code; uint8_t jt, jf; uint32_t k; };
struct fp { unsigned short len; struct sf *filter; };
enum { LINUX_PRCTL = 157, LINUX_SECCOMP = 317, LINUX_IO_URING_SETUP = 425 };
#define TRAP 0x00030000U
#define ALLOW 0x7fff0000U
#define DENY(x) {0x15,0,1,SYS_##x},{0x06,0,0,TRAP}
static int guard(int inject_fd) {
    struct sf f[] = {
        {0x20,0,0,4},{0x15,1,0,0xc000003eU},{0x06,0,0,TRAP},
        {0x20,0,0,0},
        DENY(ioctl), DENY(open), DENY(openat), DENY(openat2), DENY(creat),
        DENY(socket), DENY(socketpair), DENY(connect), DENY(sendto), DENY(sendmsg),
        {0x15,0,1,LINUX_IO_URING_SETUP},{0x06,0,0,TRAP}, DENY(execve), DENY(execveat),
        {0x15,0,7,SYS_fcntl},
        {0x20,0,0,24},{0x15,1,0,F_GETFD},{0x06,0,0,TRAP},
        {0x20,0,0,16},{0x15,0,1,(uint32_t)inject_fd},
        {0x06,0,0,0x00050000U|EOVERFLOW},{0x06,0,0,ALLOW},
        {0x06,0,0,ALLOW}
    };
    struct fp p = {(unsigned short)(sizeof f / sizeof f[0]),f};
    return syscall(LINUX_PRCTL,38L,1L,0L,0L,0L)==0 && syscall(LINUX_SECCOMP,1L,0L,&p)==0;
}
int main(void) {
    int fd[2];
    if (pipe2(fd, O_CLOEXEC)) return 1;
    int d = dup(fd[0]);
    int injected = dup(fd[0]);
    int closed = dup(fd[0]);
    if (d<0 || injected<0 || closed<0 || close(closed)) return 2;
    if (fcntl(fd[0],F_GETFD) != FD_CLOEXEC || fcntl(d,F_GETFD)!=0) return 3;
    if (!guard(injected)) return 77;
    for(unsigned i=0;i<1024;++i) {
        int marker=(int)i;
        errno=marker;
        if(isastream(d)!=0||errno!=marker)return 4;
        if(isastream(fd[0])!=0||errno!=marker)return 5;
        if(isastream(fd[1])!=0||errno!=marker)return 6;
        if(isastream(closed)!=-1||errno!=EBADF)return 7;
        errno=marker;
        if(isastream(-1)!=-1||errno!=EBADF)return 8;
        errno=marker;
        if(isastream(injected)!=-1||errno!=EOVERFLOW)return 9;
    }
    if(close(fd[0])||close(fd[1])||close(d)||close(injected))return 10;
    static const char line[]="6144 pinned isastream rows; native F_GETFD only, injected own-fd EOVERFLOW unchanged\n";
    if(write(1,line,sizeof(line)-1)!=(ssize_t)(sizeof(line)-1))return 11;
    return 0;
}

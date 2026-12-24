#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/select.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <unistd.h>

_Static_assert(sizeof(struct iovec)==16 && _Alignof(struct iovec)==8 && offsetof(struct iovec,iov_len)==8,"iovec ABI");
_Static_assert(sizeof(fd_set)==128 && _Alignof(fd_set)==8 && FD_SETSIZE==1024,"fd_set ABI");
_Static_assert(sizeof(struct pollfd)==8 && offsetof(struct pollfd,revents)==6 && sizeof(nfds_t)==8,"poll ABI");
_Static_assert(sizeof(sigset_t)==128 && sizeof(struct timespec)==16 && sizeof(struct timeval)==16,"mask/time ABI");
_Static_assert(sizeof(off_t)==8 && RWF_NOAPPEND==0x20,"offset ABI");

static volatile sig_atomic_t seen;
static void wake(int signo) { if(signo==SIGALRM) ++seen; }
static int arm(void) {
    const struct itimerval t={.it_value={.tv_sec=0,.tv_usec=25000}};
    return setitimer(ITIMER_REAL,&t,NULL);
}

static int vector_file(void) {
    const int fd=open("sparse",O_RDWR|O_CREAT|O_EXCL,0600);
    if(fd<0) return 70;
    char one[]="abc",two[]="xyz";
    struct iovec in[2]={{one,3},{two,3}};
    char ra[2]={0},rb[4]={0};
    struct iovec out[2]={{ra,2},{rb,4}};
    const off_t high=INT64_C(4294967437);
    errno=143;
    if(pwritev(fd,in,2,high)!=6 || preadv(fd,out,2,high)!=6 ||
       memcmp(ra,"ab",2)||memcmp(rb,"cxyz",4)||
       lseek(fd,0,SEEK_CUR)!=0||errno!=143) return 71;
    struct stat stat;
    if(fstat(fd,&stat)||stat.st_size!=high+6) return 72;
    if(pwritev(fd,in,2,-1)!=-1||errno!=EINVAL||preadv(fd,out,2,-1)!=-1||errno!=EINVAL||
       lseek(fd,0,SEEK_CUR)!=0) return 73;
    if(pwritev2(fd,in,2,-1,0)!=6 || lseek(fd,0,SEEK_CUR)!=6 ||
       lseek(fd,0,SEEK_SET)!=0||preadv2(fd,out,2,-1,0)!=6||lseek(fd,0,SEEK_CUR)!=6||
       memcmp(ra,"ab",2)||memcmp(rb,"cxyz",4)) return 74;
    if(pwritev2(fd,in,2,32,0)!=6||preadv2(fd,out,2,32,0)!=6||lseek(fd,0,SEEK_CUR)!=6||
       memcmp(ra,"ab",2)||memcmp(rb,"cxyz",4)||close(fd)) return 75;
    const int ap=open("append",O_RDWR|O_APPEND|O_CREAT|O_EXCL,0600);
    if(ap<0||write(ap,"012345",6)!=6) return 76;
    const ssize_t n=pwritev(ap,in,2,0);
    if(n==6) {
        if(preadv(ap,out,2,0)!=6||memcmp(ra,"ab",2)||memcmp(rb,"cxyz",4)||
            fstat(ap,&stat)||stat.st_size!=6) return 77;
        static const char ok[]="pwritev NOAPPEND overwrote fixture at offset zero\n";
        if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 78;
    } else {
        if(errno!=EOPNOTSUPP||preadv(ap,out,2,0)!=6||memcmp(ra,"01",2)||memcmp(rb,"2345",4)||
            fstat(ap,&stat)||stat.st_size!=6) return 79;
        static const char ok[]="pwritev old O_APPEND path refused without modification\n";
        if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 80;
    }
    if(close(ap)) return 81;
    return 0;
}

static int wait_ready(void) {
    int p[2];
    if(pipe(p)) return 82;
    char one[]="aa",two[]="bbb"; struct iovec in[2]={{one,2},{two,3}};
    char a[3]={0},b[2]={0}; struct iovec out[2]={{a,3},{b,2}};
    if(writev(p[1],in,2)!=5) return 83;
    fd_set rd; FD_ZERO(&rd); FD_SET(p[0],&rd);
    struct timeval tv={.tv_sec=0,.tv_usec=2000004};
    errno=144;
    if(select(p[0]+1,&rd,NULL,NULL,&tv)!=1||!FD_ISSET(p[0],&rd)||
       tv.tv_sec!=0||tv.tv_usec!=2000004||errno!=144) return 84;
    const struct timespec ts={.tv_sec=1,.tv_nsec=17};
    FD_ZERO(&rd); FD_SET(p[0],&rd);
    if(pselect(p[0]+1,&rd,NULL,NULL,&ts,NULL)!=1||!FD_ISSET(p[0],&rd)||ts.tv_sec!=1||ts.tv_nsec!=17) return 85;
    struct pollfd q[2]={{.fd=p[0],.events=POLLIN},{.fd=-1,.events=POLLIN,.revents=-1}};
    if(poll(q,2,-1)!=1 || !(q[0].revents&POLLIN) || q[1].revents) return 106;
    if(ppoll(q,2,&ts,NULL)!=1||!(q[0].revents&POLLIN)||q[1].revents||
       ts.tv_sec!=1||ts.tv_nsec!=17||readv(p[0],out,2)!=5||memcmp(a,"aab",3)||memcmp(b,"bb",2)) return 86;
    if(readv(-1,out,2)!=-1||errno!=EBADF||writev(-1,in,2)!=-1||errno!=EBADF||
       readv(p[0],out,-1)!=-1||errno!=EINVAL||writev(p[1],in,-1)!=-1||errno!=EINVAL) return 87;
    FD_ZERO(&rd); FD_SET(p[0],&rd);
    tv=(struct timeval){.tv_sec=0,.tv_usec=-1};
    if(select(p[0]+1,&rd,NULL,NULL,&tv)!=-1||errno!=EINVAL||!FD_ISSET(p[0],&rd)||tv.tv_usec!=-1) return 88;
    tv=(struct timeval){.tv_sec=-1,.tv_usec=0};
    if(select(0,NULL,NULL,NULL,&tv)!=-1||errno!=EINVAL||tv.tv_sec!=-1) return 89;
    tv=(struct timeval){.tv_sec=0,.tv_usec=0};
    if(select(-1,NULL,NULL,NULL,&tv)!=-1||errno!=EINVAL) return 90;
    const struct timespec bad1={.tv_sec=-1,.tv_nsec=0},bad2={.tv_sec=0,.tv_nsec=1000000000},bad3={.tv_sec=0,.tv_nsec=-1};
    if(pselect(0,NULL,NULL,NULL,&bad1,NULL)!=-1||errno!=EINVAL||
       pselect(0,NULL,NULL,NULL,&bad2,NULL)!=-1||errno!=EINVAL||
       ppoll(NULL,0,&bad2,NULL)!=-1||errno!=EINVAL||ppoll(NULL,0,&bad3,NULL)!=-1||errno!=EINVAL) return 91;
    const struct timespec zero={0};
    if(ppoll(NULL,0,&zero,NULL)!=0||pselect(0,NULL,NULL,NULL,&zero,NULL)!=0) return 92;
    if(write(p[1],"x",1)!=1) return 93;
    tv=(struct timeval){.tv_sec=LONG_MAX-1,.tv_usec=3500000};
    FD_ZERO(&rd); FD_SET(p[0],&rd);
    if(select(p[0]+1,&rd,NULL,NULL,&tv)!=1||!FD_ISSET(p[0],&rd)||
       tv.tv_sec!=LONG_MAX-1||tv.tv_usec!=3500000||close(p[0])||close(p[1])) return 94;
    return 0;
}
static int interruption(void) {
    struct sigaction sa={.sa_handler=wake};
    if(sigemptyset(&sa.sa_mask)||sigaction(SIGALRM,&sa,NULL)) return 95;
    struct timeval tv={.tv_sec=2,.tv_usec=7};
    if(arm()||select(0,NULL,NULL,NULL,&tv)!=-1||errno!=EINTR||seen!=1||tv.tv_sec!=2||tv.tv_usec!=7) return 96;
    sigset_t block,empty,after;
    if(sigemptyset(&block)||sigaddset(&block,SIGALRM)||sigemptyset(&empty)||sigprocmask(SIG_BLOCK,&block,NULL))
        return 97;
    const struct timespec ts={.tv_sec=2,.tv_nsec=123};
    if(arm()||pselect(0,NULL,NULL,NULL,&ts,&empty)!=-1||errno!=EINTR||seen!=2||
       ts.tv_sec!=2||ts.tv_nsec!=123||sigprocmask(SIG_SETMASK,NULL,&after)||sigismember(&after,SIGALRM)!=1)
        return 98;
    if(arm()||ppoll(NULL,0,&ts,&empty)!=-1||errno!=EINTR||seen!=3||
       ts.tv_sec!=2||ts.tv_nsec!=123||sigprocmask(SIG_SETMASK,NULL,&after)||sigismember(&after,SIGALRM)!=1||
       sigprocmask(SIG_UNBLOCK,&block,NULL)) return 99;
    int p[2];
    if(pipe(p)) return 100;
    char x=0;
    struct iovec one={.iov_base=&x,.iov_len=1};
    if(arm()||readv(p[0],&one,1)!=-1||errno!=EINTR||seen!=4) return 101;
    const int fl=fcntl(p[1],F_GETFL);
    char page[4096]={0};
    if(fl<0||fcntl(p[1],F_SETFL,fl|O_NONBLOCK)) return 102;
    for(int i=0;;i++) {
        const ssize_t n=write(p[1],page,sizeof page);
        if(n<0 && errno==EAGAIN) break;
        if(n<=0||i>1024) return 103;
    }
    if(fcntl(p[1],F_SETFL,fl)||arm()||writev(p[1],&one,1)!=-1||errno!=EINTR||
       seen!=5||close(p[0])||close(p[1])) return 104;
    return 0;
}

static int guard_windows(void) {
    unsigned char *m=mmap(NULL,3*4096,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(m==MAP_FAILED) return 107;
    struct timeval *tv=(struct timeval *)(m+4096-32);
    struct timespec *ts=(struct timespec *)(m+4096-16);
    *tv=(struct timeval){0,0};
    *ts=(struct timespec){0,0};
    if(mprotect(m,4096,PROT_READ)||mprotect(m+8192,4096,PROT_NONE)) return 108;
    struct iovec *tail=(struct iovec *)(m+8192-16);
    unsigned char *byte=m+8192-17;
    *byte='Q'; *tail=(struct iovec){byte,1};
    int p[2];
    if(pipe(p)||writev(p[1],tail,1)!=1) return 109;
    *byte=0;
    if(readv(p[0],tail,1)!=1||*byte!='Q'||close(p[0])||close(p[1])) return 110;
    sigset_t *mask=(sigset_t *)(m+8192-128);
    if(sigemptyset(mask)||select(0,NULL,NULL,NULL,tv)!=0||
       pselect(0,NULL,NULL,NULL,ts,mask)!=0||ppoll(NULL,0,ts,mask)!=0||
       tv->tv_sec!=0||tv->tv_usec!=0||ts->tv_sec!=0||ts->tv_nsec!=0||
       munmap(m,3*4096)) return 111;
    return 0;
}

int main(int argc,char **argv) {
    if(argc!=2||chdir(argv[1])) return 69;
    int e=vector_file();
    if(e) return e;
    e=wait_ready();
    if(e) return e;
    e=interruption();
    if(e) return e;
    e=guard_windows();
    if(e) return e;
    static const char msg[]="native vector offsets, guard windows, timeout copies, masks, and EINTR matched\n";
    if(write(1,msg,sizeof msg-1)!=(ssize_t)(sizeof msg-1)) return 105;
    return 32;
}

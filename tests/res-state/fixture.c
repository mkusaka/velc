#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <resolv.h>
#include <stdint.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static char label[]="fixture.invalid";
static unsigned char before[sizeof(struct __res_state)];
static res_state addr;
static int child_check(void) {
    if(__res_state()!=addr || &_res!=addr || memcmp(addr,before,sizeof before)) return 11;
    errno=EBUSY;
    if(res_init()!=0||errno!=EBUSY||memcmp(addr,before,sizeof before))return 12;
    addr->retry=-22;
    return 0;
}

static int thread_ok;
static void *thread_check(void *unused) {
    (void)unused;
    if(__res_state()==addr && &_res==addr&&!memcmp(addr,before,sizeof before)){
        errno=EAGAIN;
        if(res_init()==0&&errno==EAGAIN&&!memcmp(addr,before,sizeof before)){
            addr->retry=31;
            thread_ok=1;
        }
    }
    return NULL;
}

struct sf { uint16_t code; uint8_t jt, jf; uint32_t k; };
struct fp { unsigned short len; struct sf *filter; };
#define TRAP 0x00030000U
#define ALLOW 0x7fff0000U
#define DENY(n) {0x15,0,1,n},{0x06,0,0,TRAP}
enum { PRCTL=157, SECCOMP=317, SENDMMSG=307, IO_URING_SETUP=425 };
static int guard(void) {
    struct sf f[]={
        {0x20,0,0,4},{0x15,1,0,0xc000003eU},{0x06,0,0,TRAP},{0x20,0,0,0},
        DENY(SYS_open),DENY(SYS_openat),DENY(SYS_openat2),DENY(SYS_creat),
        DENY(SYS_socket),DENY(SYS_socketpair),DENY(SYS_connect),DENY(SYS_sendto),DENY(SYS_sendmsg),
        DENY(SENDMMSG),DENY(SYS_execve),DENY(SYS_execveat),DENY(IO_URING_SETUP),
        {0x06,0,0,ALLOW}
    };
    struct fp p={(unsigned short)(sizeof f/sizeof f[0]),f};
    return syscall(PRCTL,38L,1L,0L,0L,0L)==0&&syscall(SECCOMP,1L,0L,&p)==0;
}

int main(void) {
    if(!guard()) return 77;
    if(sizeof before!=568)return 1;
    addr=__res_state();
    if(!addr||&_res!=addr||((uintptr_t)addr&7u)||memcmp(addr,before,sizeof before))return 2;
    errno=EINTR;
    if(res_init()!=0||errno!=EINTR||memcmp(addr,before,sizeof before))return 3;
    _res.retrans=70;
    _res.retry=-88;
    _res.options=0x1234000056780000UL;
    _res.nscount=1;
    _res.nsaddr.sin_family=AF_INET;
    _res.dnsrch[1]=label;
    memcpy(_res.defdname,label,sizeof label);
    _res.ndots=9;
    _res.nsort=5;
    _res.ipv6_unavail=1;
    _res.unused=0x496001;
    _res.sort_list[9].mask=0xabcd1234;
    _res._u._ext.nssocks[2]=-55;
    _res._u._ext._initstamp[1]=0xcba43210;
    uint32_t bits;
    memcpy(&bits,(unsigned char *)addr+392,sizeof bits);
    if(bits!=(9U|(5U<<4)|(1U<<8)|(0x496001U<<9)))return 4;
    memcpy(before,addr,sizeof before);
    errno=ERANGE;
    if(__res_state()!=addr||res_init()!=0||errno!=ERANGE||memcmp(addr,before,sizeof before))return 5;
    pid_t child=fork();
    if(child<0)return 6;
    if(child==0)_exit(child_check());
    int status=-1;
    if(waitpid(child,&status,0)!=child||!WIFEXITED(status)||WEXITSTATUS(status)||memcmp(addr,before,sizeof before))return 7;
    pthread_t worker;
    if(pthread_create(&worker,NULL,thread_check,NULL)||pthread_join(worker,NULL))return 8;
    if(!thread_ok||addr->retry!=31||__res_state()!=addr)return 9;
    addr->retry=-88;
    if(memcmp(addr,before,sizeof before))return 10;
    static const char done[]="legacy resolver state: zero, stable, shared after join, child COW, res_init no-op\n";
    return write(1,done,sizeof(done)-1)==(ssize_t)(sizeof(done)-1)?0:13;
}

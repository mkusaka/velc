#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <unistd.h>

struct sf { uint16_t code; uint8_t jt, jf; uint32_t k; };
struct fp { unsigned short len; struct sf *filter; };
enum { PRCTL = 157, SECCOMP = 317, PWRITEV = 296, PWRITEV2 = 328, NOAPPEND = 0x20 };
enum { TRAP = 0x00030000U, ALLOW = 0x7fff0000U, ERROR = 0x00050000U };
struct prog { struct sf f[90]; unsigned n; };
static void emit(struct prog *p, uint16_t code, unsigned jt, unsigned jf, uint32_t k) {
    if (p->n >= sizeof p->f / sizeof p->f[0]) _exit(61);
    p->f[p->n++] = (struct sf){code,(uint8_t)jt,(uint8_t)jf,k};
}
static void match(struct prog *p, unsigned offset, uint32_t value) {
    emit(p,0x20,0,0,offset);
    emit(p,0x15,1,0,value);
    emit(p,0x06,0,0,TRAP);
}
static unsigned start(struct prog *p, unsigned syscall_number) {
    emit(p,0x20,0,0,0);
    unsigned at = p->n;
    emit(p,0x15,0,0,syscall_number);
    return at;
}
static void end(struct prog *p, unsigned at, unsigned status) {
    emit(p,0x06,0,0,status);
    p->f[at].jf = (uint8_t)(p->n-at-1);
}
static int guard(int fd,int first,int status_query,int allow_old,int64_t off) {
    struct prog p = {{0},0};
    match(&p,4,0xc000003eU); /* AUDIT_ARCH_X86_64 */
    unsigned a=start(&p,PWRITEV2);
    match(&p,16,(uint32_t)fd);
    match(&p,32,2);
    match(&p,40,(uint32_t)off);
    match(&p,44,(uint32_t)((uint64_t)off>>32));
    match(&p,48,(uint32_t)((uint64_t)off>>32));
    match(&p,56,NOAPPEND);
    end(&p,a, first ? ERROR|(unsigned)first : ALLOW);
    a=start(&p,SYS_fcntl);
    match(&p,16,(uint32_t)fd); match(&p,24,F_GETFL);
    end(&p,a,status_query<0 ? TRAP : status_query ? ERROR|(unsigned)status_query : ALLOW);
    a=start(&p,PWRITEV);
    match(&p,16,(uint32_t)fd);
    match(&p,32,2);
    match(&p,40,(uint32_t)off);
    match(&p,44,(uint32_t)((uint64_t)off>>32));
    match(&p,48,(uint32_t)((uint64_t)off>>32));
    end(&p,a,allow_old ? ALLOW : TRAP);
    unsigned deny[]={SYS_open,SYS_openat,SYS_openat2,SYS_creat,SYS_socket,SYS_connect,SYS_sendto,SYS_sendmsg,SYS_execve,SYS_execveat,425};
    for (unsigned i=0;i<sizeof deny/sizeof *deny;i++) {
        a=start(&p,deny[i]); end(&p,a,TRAP);
    }
    emit(&p,0x06,0,0,ALLOW);
    struct fp f={(unsigned short)p.n,p.f};
    return syscall(PRCTL,38L,1L,0L,0L,0L)==0 && syscall(SECCOMP,1L,0L,&f)==0;
}
int main(int argc,char **argv) {
    if(argc!=2 || argv[1][1] || argv[1][0]<'0' || argv[1][0]>'6')return 1;
    unsigned mode=(unsigned)(argv[1][0]-'0');
    int fd=memfd_create("velc-owned-vector",MFD_CLOEXEC);
    if(fd<0||write(fd,"ABCDE",5)!=5||lseek(fd,3,SEEK_SET)!=3)return 2;
    int appending=mode==2||mode==3;
    if(appending&&fcntl(fd,F_SETFL,O_APPEND))return 3;
    int first=mode==0 ? 0 : mode==1||mode==2||mode==4 ? ENOSYS : mode==3||mode==6 ? EOPNOTSUPP : EIO;
    int status_query=mode==0||mode==5 ? -1 : mode==4 ? EIO : 0;
    int allow_old=mode==1||mode==6;
    if(!guard(fd,first,status_query,allow_old,mode==6?-2:1))return 77;
    char a='x',b='y';
    struct iovec vec[]={{&a,1},{&b,1}};
    int wanted_rc=mode==0||mode==1?2:-1;
    int wanted_errno=mode==0||mode==1?EBUSY: mode==5?EIO: mode==6?EINVAL:EOPNOTSUPP;
    errno=EBUSY;
    if(pwritev(fd,vec,2,mode==6?-1:1)!=wanted_rc||errno!=wanted_errno)return 4;
    char observed[8]={0};
    if(lseek(fd,0,SEEK_CUR)!=3 || pread(fd,observed,sizeof observed,0)!=5)return 5;
    if(memcmp(observed,wanted_rc==2?"AxyDE":"ABCDE",5)||close(fd))return 6;
    char line[]="pwritev private route 0 MATCH\n"; line[22]=(char)('0'+mode);
    return write(1,line,sizeof(line)-1)==(ssize_t)(sizeof(line)-1)?0:7;
}

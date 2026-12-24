// This process only records its own prepared syscall arguments. The filter
// denies every open/openat regardless of argument correctness.
#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/wait.h>
#include <unistd.h>

struct insn { uint16_t op; uint8_t jt,jf; uint32_t k; };
struct program { uint16_t len; struct insn *filter; };
enum { LD=0x20, JEQ=0x15, RET=6, OPEN=2, OPENAT=257, ALLOW=0x7fff0000, ERR=0x50000 };
static int install(int at, int flags, unsigned mode) {
    const unsigned nr=at ? OPENAT : OPEN;
    struct insn filter[] = {
        {LD,0,0,0}, {JEQ,2,0,OPEN}, {JEQ,1,0,OPENAT}, {RET,0,0,ALLOW},
        {JEQ,0,7,nr},
        {LD,0,0,at ? 32u : 24u}, {JEQ,0,5,(unsigned)flags | 0x8000u},
        {LD,0,0,at ? 40u : 32u}, {JEQ,0,3,mode},
        {LD,0,0,16u}, {JEQ,0,1,at ? (unsigned)AT_FDCWD : 0u},
        {RET,0,0,ERR|EAGAIN}, {RET,0,0,ERR|EPROTO}
    };
    // Plain open's a0 is its filename pointer, deliberately not observed by
    // the filter. Relative openat's a0 is the verifiable C fd argument.
    if (!at) filter[10].jf=0;
    struct program p={sizeof filter/sizeof filter[0],filter};
    return syscall(157,38,1,0,0,0)!=0 || syscall(317,1,0,&p)!=0;
}
static int check(int at,int flags,unsigned supplied,unsigned passed,int omit) {
    pid_t pid=fork();
    if(pid < 0) return 0;
    if(pid == 0) {
        if(install(at,flags,passed)) _exit(90);
        errno=73;
        static const char path[]="./never-opened-velc-mode-fixture";
        int result;
        if(at) result=omit ? openat(AT_FDCWD,path,flags) : openat(AT_FDCWD,path,flags,supplied);
        else result=omit ? open(path,flags) : open(path,flags,supplied);
        _exit(result==-1 && errno==EAGAIN ? 0 : (errno==EPROTO ? 91 : 92));
    }
    int status=0;
    if(waitpid(pid,&status,0)!=pid || status!=0) {
        fprintf(stderr,"open route %d flags %x failed: %x\n",at,(unsigned)flags,(unsigned)status);
        return 0;
    }
    return 1;
}
int main(void) {
    for(int at=0;at<2;at++) {
        if(!check(at,O_RDONLY,0u,0u,1)) return 1;
        if(!check(at,O_RDONLY,0777u,0u,0)) return 2;
        if(!check(at,O_RDONLY|O_DIRECTORY,0777u,0u,0)) return 3;
        if(!check(at,0x400000|O_RDWR,0777u,0u,0)) return 4;
        if(!check(at,O_TMPFILE|O_RDWR,0643u,0643u,0)) return 5;
        if(!check(at,O_CREAT|O_WRONLY|O_CLOEXEC,0621u,0621u,0)) return 6;
    }
    puts("PASS open and openat mode/flag plan: twelve actual syscall entry observations, no paths opened");
    return 0;
}

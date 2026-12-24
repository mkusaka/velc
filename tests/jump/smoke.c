#define _GNU_SOURCE 1
#include <setjmp.h>
#include <signal.h>
#include <stddef.h>
#include <sys/mman.h>
#include <unistd.h>

_Static_assert(sizeof(jmp_buf)==200 && _Alignof(jmp_buf)==8, "jmp ABI");
_Static_assert(sizeof(sigjmp_buf)==200 && _Alignof(sigjmp_buf)==8, "sigjmp ABI");
_Static_assert(offsetof(struct __jmp_buf_tag,__jb)==0, "register window");
_Static_assert(offsetof(struct __jmp_buf_tag,__fl)==64, "continuation");
_Static_assert(offsetof(struct __jmp_buf_tag,__ss)==72, "mask payload");
extern int __setjmp(jmp_buf) __attribute__((returns_twice));
extern int __sigsetjmp(sigjmp_buf,int) __attribute__((returns_twice));
extern int check_registers(void);
static jmp_buf *env;
static sigset_t one;
static int blocked(void) {
    sigset_t mask;
    return sigprocmask(SIG_SETMASK, 0, &mask) ? -1 : sigismember(&mask,SIGUSR1);
}
static _Noreturn void die(int code) { _exit(code); }
static void plain(void) {
    switch (setjmp(*env)) {
        case 0: longjmp(*env,0);
        case 1: break;
        default: die(1);
    }
    switch (_setjmp(*env)) {
        case 0: _longjmp(*env,-0x7fffffff-1);
        case (-0x7fffffff-1): break;
        default: die(2);
    }
    switch (__setjmp(*env)) {
        case 0: longjmp(*env,0x7fffffff);
        case 0x7fffffff: break;
        default: die(3);
    }
}
static void masked(void) {
    if (sigemptyset(&one)||sigaddset(&one,SIGUSR1)||sigprocmask(SIG_BLOCK,&one,0)||blocked()!=1) die(4);
    switch (sigsetjmp(*env,-3)) {
        case 0:
            if (sigprocmask(SIG_UNBLOCK,&one,0)||blocked()!=0) die(5);
            siglongjmp(*env,0);
        case 1:
            if (blocked()!=1) die(6);
            break;
        default: die(7);
    }
    switch (__sigsetjmp(*env,0)) {
        case 0:
            if (sigprocmask(SIG_UNBLOCK,&one,0)||blocked()!=0) die(8);
            siglongjmp(*env,-23);
        case -23:
            if (blocked()!=0) die(9);
            break;
        default: die(10);
    }
    switch (sigsetjmp(*env,1)) {
        case 0:
            if (sigprocmask(SIG_BLOCK,&one,0)||blocked()!=1) die(11);
            longjmp(*env,71);
        case 71:
            if (blocked()!=0) die(12);
            break;
        default: die(13);
    }
}

static volatile sig_atomic_t seen;
static void signal_handler(int sig) {
    seen = sig;
    siglongjmp(*env,55);
}
static void from_handler(void) {
    if (signal(SIGUSR1, signal_handler)==SIG_ERR || blocked()!=0) die(19);
    switch (sigsetjmp(*env,1)) {
        case 0:
            if (raise(SIGUSR1)) die(20);
            die(21);
        case 55:
            if (seen!=SIGUSR1 || blocked()!=0) die(22);
            break;
        default: die(23);
    }
}
int main(void) {
    const int page=4096;
    char *mem=mmap(0,3*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (mem==MAP_FAILED || mprotect(mem+page,page,PROT_READ|PROT_WRITE)) die(14);
    env=(jmp_buf *)(mem+2*page-sizeof(jmp_buf));
    plain();
    masked();
    from_handler();
    env=(jmp_buf *)(mem+page);
    plain();
    masked();
    from_handler();
    if (!check_registers()) die(15);
    if (munmap(mem,3*page)) die(16);
    static const char success[]="guarded jump contexts and masks passed\n";
    if (write(1,success,sizeof(success)-1)!=(ssize_t)(sizeof(success)-1)) die(17);
    return 48;
}

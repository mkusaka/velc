#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stddef.h>
#include <time.h>
#include <unistd.h>
_Static_assert(sizeof(siginfo_t)==128 && _Alignof(siginfo_t)==8 && offsetof(siginfo_t,si_signo)==0,"siginfo ABI");
_Static_assert(sizeof(struct timespec)==16 && offsetof(struct timespec,tv_nsec)==8,"timeout ABI");
static volatile sig_atomic_t seen;
static void handler(int sig) { if (sig==SIGUSR1) ++seen; }
#define CK(x) do { if (!(x)) { (void)write(1,"FAIL:" #x "\n",sizeof("FAIL:" #x "\n")-1); return 2; } } while (0)
int main(void) {
    sigset_t set, old, pending;
    struct timespec zero={0,0}, bad={0,1000000000L};
    siginfo_t info;
    int signo=-7;
    CK(sigemptyset(&set)==0 && sigaddset(&set,SIGUSR1)==0);
    CK(signal(SIGUSR1,handler)!=SIG_ERR);
    CK(sigprocmask(SIG_BLOCK,&set,&old)==0);
    CK(sigtimedwait(&set,&info,&zero)==-1 && errno==EAGAIN);
    CK(sigtimedwait(&set,&info,&bad)==-1 && errno==EINVAL);
    CK(raise(SIGUSR1)==0 && seen==0);
    errno=123;
    CK(sigtimedwait(&set,&info,&zero)==SIGUSR1 && info.si_signo==SIGUSR1 && info.si_code==SI_TKILL && errno==123);
    CK(raise(SIGUSR1)==0 && sigwaitinfo(&set,&info)==SIGUSR1 && info.si_signo==SIGUSR1);
    CK(raise(SIGUSR1)==0 && sigwait(&set,&signo)==0 && signo==SIGUSR1 && seen==0);
    CK(sigpending(&pending)==0 && !sigismember(&pending,SIGUSR1));
    CK(raise(SIGUSR1)==0 && sigwaitinfo(&set,0)==SIGUSR1);
    CK(raise(SIGUSR1)==0 && seen==0);
    CK(sigsuspend(&old)==-1 && errno==EINTR && seen==1);
    CK(sigprocmask(SIG_SETMASK,0,&pending)==0 && sigismember(&pending,SIGUSR1));
    CK(sigprocmask(SIG_SETMASK,&old,0)==0);
    (void)write(1,"sigwait passed\n",sizeof("sigwait passed\n")-1);
    return 49;
}

#define _XOPEN_SOURCE 700
#include <signal.h>
#include <errno.h>
#include <stdio.h>
static volatile sig_atomic_t first, second;
static void check_one(int s) { if (s==SIGUSR1) ++first; }
static void check_two(int s) { if (s==SIGUSR2) ++second; }
#define CHECK(x) do { if (!(x)) { fprintf(stderr, "XSI signal check %d\n", __LINE__); return 1; } } while (0)
static int mask_has(int s)
{
    sigset_t now;
    return sigprocmask(SIG_SETMASK,0,&now) ? -1 : sigismember(&now,s);
}
int main(void)
{
    struct sigaction install = {0}, before = {0}, after = {0};
    const int invalid[]={-1,0,32,33,34,65};
    CHECK(sigemptyset(&install.sa_mask)==0);
    CHECK(sigaddset(&install.sa_mask,SIGUSR2)==0);
    install.sa_handler=check_one;
    install.sa_flags=SA_RESTART|SA_NODEFER;
    CHECK(sigaction(SIGUSR1,&install,0)==0 && sigaction(SIGUSR1,0,&before)==0);
    CHECK(siginterrupt(SIGUSR1,-4)==0 && sigaction(SIGUSR1,0,&after)==0);
    CHECK(after.sa_handler==check_one && after.sa_flags==(before.sa_flags&~SA_RESTART));
    CHECK(sigismember(&after.sa_mask,SIGUSR2)==1);
    CHECK(siginterrupt(SIGUSR1,0)==0 && sigaction(SIGUSR1,0,&after)==0);
    CHECK(after.sa_flags==before.sa_flags && sigismember(&after.sa_mask,SIGUSR2)==1);
    for (unsigned i=0;i<sizeof invalid/sizeof *invalid;i++) {
        int s=invalid[i];
        errno=0; CHECK(sighold(s)==-1 && errno==EINVAL);
        errno=0; CHECK(sigrelse(s)==-1 && errno==EINVAL);
        errno=0; CHECK(sigignore(s)==-1 && errno==EINVAL);
        errno=0; CHECK(siginterrupt(s,1)==-1 && errno==EINVAL);
        errno=0; CHECK(sigpause(s)==-1 && errno==EINVAL);
        errno=0; CHECK(sigset(s,SIG_HOLD)==SIG_ERR && errno==EINVAL);
    }
    CHECK(sigset(SIGUSR2,check_two)==SIG_DFL);
    CHECK(sigset(SIGUSR1,SIG_HOLD)==check_one && mask_has(SIGUSR1)==1);
    CHECK(sigset(SIGUSR1,SIG_HOLD)==SIG_HOLD && mask_has(SIGUSR1)==1);
    CHECK(sighold(SIGUSR2)==0 && mask_has(SIGUSR2)==1);
    CHECK(raise(SIGUSR1)==0 && raise(SIGUSR2)==0 && first==0 && second==0);
    sigset_t pending;
    CHECK(sigpending(&pending)==0 && sigismember(&pending,SIGUSR1)==1 && sigismember(&pending,SIGUSR2)==1);
    errno=0;
    CHECK(sigpause(SIGUSR1)==-1 && errno==EINTR && first==1 && second==0);
    CHECK(mask_has(SIGUSR1)==1 && mask_has(SIGUSR2)==1);
    CHECK(sigrelse(SIGUSR2)==0 && mask_has(SIGUSR2)==0 && second==1);
    CHECK(sigset(SIGUSR1,SIG_IGN)==SIG_HOLD && mask_has(SIGUSR1)==0);
    CHECK(sigaction(SIGUSR1,0,&after)==0 && after.sa_handler==SIG_IGN);
    CHECK((after.sa_flags&(SA_RESTART|SA_NODEFER))==0 && sigismember(&after.sa_mask,SIGUSR2)==0);
    CHECK(raise(SIGUSR1)==0 && first==1);
    CHECK(sigignore(SIGUSR2)==0 && sigaction(SIGUSR2,0,&after)==0 && after.sa_handler==SIG_IGN);
    CHECK(raise(SIGUSR2)==0 && second==1);
    CHECK(sigset(SIGUSR1,check_one)==SIG_IGN);
    CHECK(sighold(64)==0 && mask_has(64)==1 && sigrelse(64)==0 && mask_has(64)==0);
    errno=0; CHECK(sigignore(SIGKILL)==-1 && errno==EINVAL);
    puts("XSI signal mask/action/pending semantics passed");
    return 0;
}

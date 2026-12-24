#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <unistd.h>
_Static_assert(sizeof(sigset_t) == 128 && _Alignof(sigset_t) == 8, "musl sigset ABI");
#define APPBITS 0xfffffffc7fffffffUL
#define SPECIAL 0x0000000380000000UL

static void stamp(sigset_t *s) {
    for (size_t i=0; i<sizeof(*s); ++i) ((unsigned char*)s)[i] = 0xaf;
}
static int tail(const sigset_t *s) {
    for (size_t i=8; i<sizeof(*s); ++i) if (((const unsigned char*)s)[i] != 0xaf) return 0;
    return 1;
}
#define CHK(p) do { if (!(p)) { (void)write(1, "failed:" #p "\n", sizeof("failed:" #p "\n")-1); return 19; } } while (0)
static volatile sig_atomic_t seen;
static void catch(int n) { if (n == SIGUSR1) ++seen; }
static pid_t mypid(void) {
    long n = 39;
    __asm__ volatile("syscall": "+a"(n): : "rcx","r11","memory");
    return (pid_t)n;
}
static long raw_mask(const sigset_t *set, sigset_t *old) {
    long n = 14;
    register long count __asm__("r10") = 8;
    __asm__ volatile("syscall": "+a"(n):"D"((long)SIG_SETMASK),"S"(set),"d"(old),"r"(count):"rcx","r11","memory");
    return n;
}

int main(void) {
    sigset_t set, old, s, dest, pending;
    stamp(&set); stamp(&old); stamp(&s); stamp(&dest); stamp(&pending);
    errno = 123;
    CHK(sigemptyset(&set) == 0 && set.__bits[0] == 0 && tail(&set) && errno == 123);
    CHK(sigisemptyset(&set) == 1);
    CHK(sigfillset(&set) == 0 && set.__bits[0] == APPBITS && tail(&set) && errno == 123);
    for (int sig=1; sig<=64; ++sig) {
        unsigned long expected = 1UL << (sig-1);
        if (32<=sig && sig<=34) {
            CHK(sigismember(&set,sig) == 0 && errno == 123);
            CHK(sigaddset(&set,sig) == -1 && errno == EINVAL && set.__bits[0] == APPBITS);
            errno = 123;
            CHK(sigdelset(&set,sig) == -1 && errno == EINVAL && set.__bits[0] == APPBITS);
            set.__bits[0] |= expected;
            errno = 123;
            CHK(sigismember(&set,sig) == 1 && errno == 123);
            set.__bits[0] &= ~expected;
        } else {
            CHK(sigismember(&set,sig) == 1 && errno == 123);
            CHK(sigdelset(&set,sig) == 0 && (set.__bits[0] & expected) == 0 && errno == 123);
            CHK(sigaddset(&set,sig) == 0 && set.__bits[0] == APPBITS && errno == 123);
        }
        CHK(tail(&set));
    }
    const int invalid[] = {INT_MIN, -1, 0, 65, INT_MAX};
    for (size_t i = 0; i < sizeof(invalid)/sizeof(invalid[0]); ++i) {
        CHK(sigismember(&set,invalid[i]) == 0 && errno == 123);
        CHK(sigaddset(&set,invalid[i]) == -1 && errno == EINVAL);
        errno = 123;
        CHK(sigdelset(&set,invalid[i]) == -1 && errno == EINVAL);
        errno = 123;
    }
    CHK(sigemptyset(&set) == 0 && sigemptyset(&s) == 0);
    CHK(sigaddset(&set,SIGUSR1) == 0 && sigaddset(&s,SIGUSR2) == 0);
    CHK(sigorset(&dest,&set,&s) == 0 && sigismember(&dest,SIGUSR1) && sigismember(&dest,SIGUSR2));
    CHK(sigandset(&dest,&dest,&s) == 0 && !sigismember(&dest,SIGUSR1) && sigismember(&dest,SIGUSR2) && tail(&dest));
    CHK(sigandset(&dest,&set,&dest) == 0 && sigisemptyset(&dest) && tail(&dest));

    CHK(signal(SIGUSR1,catch) != SIG_ERR);
    CHK(pthread_sigmask(INT_MIN,&set,&old) == EINVAL && errno == 123 && tail(&old));
    CHK(pthread_sigmask(INT_MIN,0,&old) == 0 && errno == 123 && tail(&old));
    CHK(sigprocmask(INT_MIN,&set,0) == -1 && errno == EINVAL);
    errno = 123;
    CHK(sigprocmask(SIG_BLOCK,&set,&old) == 0 && errno == 123 && tail(&old));
    CHK(!sigismember(&old,SIGUSR1));
    CHK(raise(SIGUSR1) == 0 && seen == 0);
    CHK(sigpending(&pending) == 0 && tail(&pending) && sigismember(&pending,SIGUSR1));
    CHK(sigprocmask(SIG_SETMASK,&old,0) == 0 && seen == 1);
    CHK(sigpending(&pending) == 0 && !sigismember(&pending,SIGUSR1));

    CHK(kill(mypid(),0) == 0);
    CHK(kill(mypid(),SIGUSR1) == 0 && seen == 2);
    CHK(kill(mypid(),65) == -1 && errno == EINVAL);
    CHK(raise(65) == -1 && errno == EINVAL);
    CHK(raise(0) == 0 && seen == 2);
    CHK(raise(SIGUSR1) == 0 && seen == 3);

    // Scope the manual reserved-bit mask to this process and do not deliver
    // reserved signals. Verify filtering/query semantics of actual wrappers.
    CHK(sigemptyset(&s) == 0);
    s.__bits[0] |= SPECIAL;
    CHK(raw_mask(&s,&dest) == 0);
    CHK(sigprocmask(SIG_SETMASK,0,&old) == 0 && (old.__bits[0] & SPECIAL) == 0 && tail(&old));
    CHK(pthread_sigmask(SIG_SETMASK,0,&old) == 0 && (old.__bits[0] & SPECIAL) == 0 && tail(&old));
    CHK(raw_mask(&dest,0) == 0);

    (void)write(1,"caller-thread mask and delivery passed\n",sizeof("caller-thread mask and delivery passed\n") - 1);
    return 47;
}

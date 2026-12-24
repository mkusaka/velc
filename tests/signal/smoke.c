#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <unistd.h>
#include <assert.h>
_Static_assert(sizeof(struct sigaction) == 152 && offsetof(struct sigaction, sa_mask) == 8
    && offsetof(struct sigaction, sa_flags) == 136 && offsetof(struct sigaction, sa_restorer) == 144, "musl signal ABI");
#include <assert.h>
_Static_assert(sizeof(stack_t) == 24 && offsetof(stack_t, ss_flags) == 8 && offsetof(stack_t, ss_size) == 16, "musl stack ABI");

static long call3(long n, long a, long b, long c) {
    asm volatile("syscall": "+a"(n): "D"(a), "S"(b), "d"(c): "rcx","r11","memory");
    return n;
}
static long syscall_sigmask(long how, const unsigned long *in, unsigned long *out) {
    long n = 14;
    register long d asm("r10") = 8;
    asm volatile("syscall": "+a"(n): "D"(how),"S"(in),"d"(out),"r"(d):"rcx","r11","memory");
    return n;
}
static void invoke(int n) { call3(200, call3(186,0,0,0), n, 0); }
static void output(const char *p, size_t n) { call3(1, 1, (long)p, n); }
#define CHK(p) do { if (!(p)) { output("failed:" #p "\n", sizeof("failed:" #p "\n")-1); return 41; } } while (0)
static volatile sig_atomic_t seen;
static unsigned char stack[65536] __attribute__((aligned(16)));
static void one(int n) { seen = n; }
static void alt(int n, siginfo_t *info, void *context) {
    volatile char local;
    uintptr_t addr = (uintptr_t)&local;
    stack_t state;
    if (n == SIGUSR1 && info->si_signo == n && context && addr >= (uintptr_t)stack
        && addr < (uintptr_t)(stack + sizeof(stack)) && sigaltstack(0, &state) == 0
        && (state.ss_flags & SS_ONSTACK)) seen = 100;
}
static void abrt(int n) {
    if (n == SIGABRT) output("abort handler\n",14);
}

int main(int argc, char **argv) {
    if (argc > 1) {
        if (argv[1][0] == 'a') signal(SIGABRT,abrt);
        if (argv[1][0] == 'i') signal(SIGABRT,SIG_IGN);
        if (argv[1][0] == 'b') {
            signal(SIGABRT,abrt);
            unsigned long mask = 1UL << (SIGABRT-1);
            CHK(syscall_sigmask(0,&mask,0) == 0);
        }
        if (argv[1][0] == 'f') __assert_fail("a < b", "file.c", 27, "example");
        abort();
    }

    int invalid[] = {-2147483647-1, -1, 0, 32, 33, 34, 65, 2147483647};
    for (unsigned i=0; i<sizeof(invalid)/sizeof(invalid[0]); ++i) {
        errno = 0;
        CHK(sigaction(invalid[i],0,0) == -1 && errno == EINVAL);
        errno = 0;
        CHK(signal(invalid[i],one) == SIG_ERR && errno == EINVAL);
    }
    errno = 122;
    CHK(signal(SIGUSR1,one) == SIG_DFL && errno == 122);
    invoke(SIGUSR1);
    CHK(seen == SIGUSR1);

    struct sigaction old;
    for (unsigned i=0; i<sizeof(old); ++i) ((volatile unsigned char*)&old)[i] = 0xaa;
    CHK(sigaction(SIGUSR1,0,&old) == 0 && old.sa_handler == one && (old.sa_flags & SA_RESTART));
    for (unsigned i=16; i<136; ++i) CHK(((unsigned char*)&old)[i] == 0xaa);
    for (unsigned i=144; i<152; ++i) CHK(((unsigned char*)&old)[i] == 0xaa);

    struct sigaction a = { .sa_handler = one, .sa_flags = SA_RESETHAND };
    CHK(sigaction(SIGUSR1,&a,0) == 0);
    seen = 0; invoke(SIGUSR1); CHK(seen == SIGUSR1);
    CHK(sigaction(SIGUSR1,0,&old) == 0 && old.sa_handler == SIG_DFL);
    CHK(sigaction(SIGKILL,&a,0) == -1 && errno == EINVAL);
    CHK(sigaction(SIGSTOP,&a,0) == -1 && errno == EINVAL);
    CHK(sigaction(35,0,&old) == 0 && sigaction(64,0,&old) == 0);

    stack_t s = { .ss_sp = stack, .ss_size = 1, .ss_flags = SS_ONSTACK };
    CHK(sigaltstack(&s,0) == -1 && errno == ENOMEM);
    s.ss_size = sizeof(stack);
    CHK(sigaltstack(&s,0) == -1 && errno == EINVAL);
    s.ss_flags = 0;
    CHK(sigaltstack(&s,0) == 0);
    s.ss_sp = 0; s.ss_size = 0; s.ss_flags = 0;
    CHK(sigaltstack(0,&s) == 0 && s.ss_sp == stack && s.ss_size == sizeof(stack) && s.ss_flags == 0);
    a.sa_sigaction = alt; a.sa_flags = SA_SIGINFO | SA_ONSTACK;
    CHK(sigaction(SIGUSR1,&a,0) == 0); seen = 0; invoke(SIGUSR1);
    CHK(seen == 100);
    s.ss_flags = SS_DISABLE;
    CHK(sigaltstack(&s,0) == 0 && sigaltstack(0,&s) == 0 && (s.ss_flags & SS_DISABLE));
    output("signal ABI+delivery passed\n", 27);
    return 37;
}

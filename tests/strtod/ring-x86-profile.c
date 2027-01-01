#define _GNU_SOURCE
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/time.h>
#include <ucontext.h>
#include <unistd.h>

enum { N = 2048 };
static volatile uintptr_t pcs[N];
static volatile sig_atomic_t n;
static volatile long double sink;
static void sample(int sig, siginfo_t *info, void *ctx)
{
    (void)sig;
    (void)info;
    if (n < N) {
        pcs[n] = ((ucontext_t *)ctx)->uc_mcontext.gregs[REG_RIP];
        ++n;
    }
}

int main(int argc, char **argv)
{
    if (argc != 2) return 1;
    struct sigaction sa = {.sa_sigaction = sample, .sa_flags = SA_SIGINFO};
    if (sigemptyset(&sa.sa_mask) || sigaction(SIGPROF, &sa, 0)) return 2;
    struct itimerval tick = {{0, 500}, {0, 500}}, stop = {{0, 0}, {0, 0}};
    const char *s = "3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651!";
    char *end;
    long double out;
    if (setitimer(ITIMER_PROF, &tick, 0)) return 3;
    if (argv[1][0] == 's' && argv[1][1] == 'c') {
        while (n < N) {
            if (sscanf(s, "%Lf", &out) != 1 || out != 3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651L) return 4;
            sink = out;
        }
    } else {
        while (n < N) {
            out = strtold(s, &end);
            if (*end != '!' || out != 3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651L) return 5;
            sink = out;
        }
    }
    if (setitimer(ITIMER_PROF, &stop, 0)) return 6;
    return write(1, (const void *)pcs, sizeof pcs) != sizeof pcs;
}

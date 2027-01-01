#include <errno.h>
#include <fenv.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>

static void trapped(int signo, siginfo_t *info, void *context)
{
    (void)context;
    _exit(signo == SIGFPE && info->si_code == FPE_FLTRES ? 10 : 11);
}

static int check(const char *text, unsigned short pc, int round, int masked, int inexact)
{
    pid_t child = fork();
    if (child < 0) return 1;
    if (child == 0) {
        struct sigaction sa = {.sa_sigaction = trapped, .sa_flags = SA_SIGINFO};
        if (sigemptyset(&sa.sa_mask) || sigaction(SIGFPE, &sa, 0)) _exit(2);
        if (fesetround(round) || feclearexcept(FE_ALL_EXCEPT)) _exit(3);
        unsigned short control, actual;
        __asm__ volatile ("fnstcw %0" : "=m" (control));
        control = (control & ~0x0300) | pc | 0x003f;
        if (!masked) control &= ~0x0020;
        __asm__ volatile ("fldcw %0" : : "m" (control));
        errno = 91;
        char *end;
        volatile long double out = strtold(text, &end);
        (void)out;
        __asm__ volatile ("fwait; fnstcw %0" : "=m" (actual));
        if (actual != control || *end || errno != 91) _exit(4);
        if (fetestexcept(FE_ALL_EXCEPT) != (inexact ? FE_INEXACT : 0)) _exit(5);
        _exit(0);
    }
    int status = 0;
    if (waitpid(child, &status, 0) != child) return 1;
    int expected = !masked && inexact ? 10 : 0;
    if (!WIFEXITED(status) || WEXITSTATUS(status) != expected) {
        fprintf(stderr, "%s PC=%04x RC=%x masked=%d: status=%04x expected exit=%d\n",
                text, pc, round, masked, status, expected);
        return 1;
    }
    return 0;
}

int main(void)
{
    const unsigned short pc[] = {0x0000, 0x0200, 0x0300};
    const int round[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    for (unsigned i = 0; i < sizeof pc / sizeof *pc; ++i)
        for (unsigned j = 0; j < sizeof round / sizeof *round; ++j)
            for (int masked = 0; masked <= 1; ++masked)
                if (check("0x1.8p+0", pc[i], round[j], masked, 0) ||
                    check("0x1.0000000000000001p+0", pc[i], round[j], masked, 1) ||
                    check("1.1", pc[i], round[j], masked, 1)) return 1;
    puts("72 binary80 x87 control-word, flag and precision-trap cases passed");
    return 0;
}

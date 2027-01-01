#include <errno.h>
#include <fenv.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>

static int err_kind(void)
{
    return errno == ERANGE ? 1 : errno == 91 ? 2 : 3;
}

static void trapped(int signo, siginfo_t *info, void *context)
{
    (void)context;
    _exit(signo == SIGFPE ? 128 + (info->si_code & 15)*4 + err_kind() : 255);
}

int main(void)
{
    static const char *const inputs[] = {
        "1e8222", "1e8221", "1.1e4932", "1e4933", "1e-16575", "1e-16574", "3.64e-4951",
        "0x1p+16478", "0x1p+16477", "0x1p+16384", "0x1p-16543", "0x1p-16542",
        "0x1.ffffffffffffffffp-16446", "0x1.123456789abcdefp+17000",
        "0x1.123456789abcdefp-17000",
    };
    static const int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    static const unsigned short precisions[] = {0x000,0x200,0x300};
    static const unsigned short exceptions[] = {0x00,0x08,0x10,0x20};
    for (unsigned s = 0; s < sizeof inputs/sizeof *inputs; ++s) {
        wchar_t wide[48];
        if (mbstowcs(wide, inputs[s], sizeof wide/sizeof *wide) == (size_t)-1) return 2;
        for (unsigned k=0; k<sizeof precisions/sizeof *precisions; ++k)
        for (unsigned m=0; m<sizeof modes/sizeof *modes; ++m)
        for (unsigned e=0; e<sizeof exceptions/sizeof *exceptions; ++e)
        for (unsigned op=0; op<4; ++op) {
            pid_t child=fork();
            if (child < 0) return 3;
            if (!child) {
                struct sigaction sa={.sa_sigaction=trapped,.sa_flags=SA_SIGINFO};
                if (sigemptyset(&sa.sa_mask)||sigaction(SIGFPE,&sa,NULL)) _exit(250);
                if (fesetround(modes[m])||feclearexcept(FE_ALL_EXCEPT)) _exit(251);
                unsigned short cw, after;
                __asm__ volatile("fnstcw %0" : "=m" (cw));
                cw=((cw&~0x300)|precisions[k]|0x3f)&~exceptions[e];
                __asm__ volatile("fldcw %0" : : "m" (cw));
                errno=91;
                volatile long double value __attribute__((unused));
                int used=0;
                if (op==0) { char *end; value=strtold(inputs[s],&end); used=*end==0; }
                else if (op==1) { wchar_t *end; value=wcstold(wide,&end); used=*end==0; }
                else {
                    long double out;
                    int ret=op==2 ? sscanf(inputs[s],"%Lf",&out) : swscanf(wide,L"%Lf",&out);
                    used=ret==1;
                    if (used) value=out;
                }
                __asm__ volatile("fwait; fnstcw %0" : "=m"(after));
                if (after!=cw||!used) _exit(252);
                if (err_kind()==3) _exit(249);
                _exit((fetestexcept(FE_ALL_EXCEPT)&0x3f)+err_kind()*64-64);
            }
            int status;
            if (waitpid(child,&status,0)!=child || !WIFEXITED(status) || WEXITSTATUS(status)>=250) return 4;
            printf("%u %u %u %u %u %02x\n",s,k,m,e,op,WEXITSTATUS(status));
        }
    }
    return 0;
}

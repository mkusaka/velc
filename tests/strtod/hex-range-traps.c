#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>

static int error_class(void) { return errno == ERANGE ? 1 : errno == 91 ? 0 : 2; }
static void trapped(int signo, siginfo_t *inf, void *context) {
    (void)context;
    _exit(signo == SIGFPE ? 128 + (inf->si_code & 15)*4 + error_class() : 255);
}
static volatile float f;
static volatile double d;
static volatile long double l;
int main(void) {
    static const char *const inputs[]={
        "0x1.2", "0x1.abcdefgh", "-0x1.abcdef123456789123", "0x1ffffff0f",
        "0x1p128", "0x1p178", "-0x1.8p-149", "0x1.fffffffffffffp-151",
        "0x80000001.8p-1075", "0x1p1024", "0x1p1103", "0x1.fffffffffffffp-1076",
        "-0x1p16384", "0x1p16500", "0x1.ffffffffffffffffp-16446", "-0x1.ffffffffffffffffp-16574",
    };
    static const int rounds[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    static const unsigned pcs[]={0,0x200,0x300};
    static const unsigned masks[]={0,8,16,32};
    for(unsigned i=0;i<sizeof inputs/sizeof *inputs;++i) {
        wchar_t wide[40];
        if (mbstowcs(wide,inputs[i],sizeof wide/sizeof *wide)==(size_t)-1) return 2;
        for(unsigned p=0;p<3;++p) for(unsigned m=0;m<4;++m)
        for(unsigned e=0;e<4;++e) for(unsigned op=0;op<6;++op) {
            pid_t child=fork();
            if(child<0) return 3;
            if(!child) {
                struct sigaction sa={.sa_sigaction=trapped,.sa_flags=SA_SIGINFO};
                if(sigemptyset(&sa.sa_mask)||sigaction(SIGFPE,&sa,NULL)) _exit(249);
                if(fesetround(rounds[m])||feclearexcept(FE_ALL_EXCEPT)) _exit(250);
                unsigned short cw,after,status;
                unsigned mx;
                __asm__ volatile("fnstcw %0":"=m"(cw));
                cw=((cw&~0x300u)|pcs[p]|0x3f)&~masks[e];
                __asm__ volatile("fldcw %0"::"m"(cw):"memory");
                char *end; wchar_t *wend;
                errno=91;
                switch(op) {
                case 0: f=strtof(inputs[i],&end); break;
                case 1: d=strtod(inputs[i],&end); break;
                case 2: l=strtold(inputs[i],&end); break;
                case 3: f=wcstof(wide,&wend); break;
                case 4: d=wcstod(wide,&wend); break;
                case 5: l=wcstold(wide,&wend); break;
                }
                __asm__ volatile("fwait; fnstcw %0; fnstsw %1; stmxcsr %2":"=m"(after),"=am"(status),"=m"(mx));
                if(after!=cw||error_class()>1) _exit(251);
                if((unsigned)fetestexcept(FE_ALL_EXCEPT)!=((status|mx)&FE_ALL_EXCEPT)) _exit(252);
                int used=op<3 ? end-inputs[i] : wend-wide;
                if(used<3||used>32) _exit(253);
                _exit((status&63)|error_class()<<6);
            }
            int s;
            if(waitpid(child,&s,0)!=child||!WIFEXITED(s)||WEXITSTATUS(s)>=249) return 4;
            printf("%u %u %u %u %u %x\n",i,p,m,e,op,WEXITSTATUS(s));
        }
    }
    return 0;
}

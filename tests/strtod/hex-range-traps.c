#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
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
struct ends { char *narrow; wchar_t *wide; int returned; };
/* Note that a long double entry came back before anything waits for a pending x87 exception. */
static long double marked(void *entry, const void *text, void *end, int *returned) {
    long double value;
    register int *mark __asm__("r13")=returned;
    register long double *result __asm__("r14")=&value;
    __asm__ volatile("mov %%rsp,%%r12\n\tsub $128,%%rsp\n\tand $-16,%%rsp\n\tcall *%%rbx\n\t"
        "mov %%r12,%%rsp\n\tmovl $1,(%%r13)\n\tfstpt (%%r14)"
        : "+D"(text), "+S"(end)
        : "b"(entry), "r"(mark), "r"(result)
        : "rax","rcx","rdx","r8","r9","r10","r11","r12","xmm0","xmm1","xmm2","xmm3","xmm4","xmm5","xmm6","xmm7",
          "xmm8","xmm9","xmm10","xmm11","xmm12","xmm13","xmm14","xmm15",
          "st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)","memory","cc");
    return value;
}
int main(void) {
    static const char *const inputs[]={
        "0x1.2", "0x1.abcdefgh", "-0x1.abcdef123456789123", "0x1ffffff0f",
        "0x1p128", "0x1p178!", "-0x1.8p-149", "0x1.fffffffffffffp-151",
        "0x80000001.8p-1075", "0x1p1024", "0x1p1103!", "0x1.fffffffffffffp-1076",
        "-0x1p16384", "0x1p16500!", "0x1.ffffffffffffffffp-16446", "-0x1.ffffffffffffffffp-16574",
    };
    static const int rounds[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    static const unsigned pcs[]={0,0x200,0x300};
    static const unsigned masks[]={0,8,16,32};
    struct ends *shared=mmap(NULL,sizeof *shared,PROT_READ|PROT_WRITE,
        MAP_SHARED|MAP_ANONYMOUS,-1,0);
    if(shared==MAP_FAILED) return 5;
    for(unsigned i=0;i<sizeof inputs/sizeof *inputs;++i) {
        wchar_t wide[40];
        size_t len=mbstowcs(wide,inputs[i],sizeof wide/sizeof *wide);
        if(len==(size_t)-1||len>=sizeof wide/sizeof *wide) return 2;
        for(unsigned p=0;p<3;++p) for(unsigned m=0;m<4;++m)
        for(unsigned e=0;e<4;++e) for(unsigned op=0;op<6;++op) {
            *shared=(struct ends){0};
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
                errno=91;
                switch(op) {
                case 0: f=strtof(inputs[i],&shared->narrow); break;
                case 1: d=strtod(inputs[i],&shared->narrow); break;
                case 2: l=marked((void*)strtold,inputs[i],&shared->narrow,&shared->returned); break;
                case 3: f=wcstof(wide,&shared->wide); break;
                case 4: d=wcstod(wide,&shared->wide); break;
                case 5: l=marked((void*)wcstold,wide,&shared->wide,&shared->returned); break;
                }
                __asm__ volatile("fwait; fnstcw %0; fnstsw %1; stmxcsr %2":"=m"(after),"=am"(status),"=m"(mx));
                if(after!=cw||error_class()>1) _exit(251);
                if((unsigned)fetestexcept(FE_ALL_EXCEPT)!=((status|mx)&FE_ALL_EXCEPT)) _exit(252);
                _exit((status&63)|error_class()<<6);
            }
            int s;
            if(waitpid(child,&s,0)!=child||!WIFEXITED(s)||WEXITSTATUS(s)>=249) return 4;
            // Read the caller's slot even if the child never returned from the conversion.
            struct ends ends=*(volatile struct ends*)shared;
            int used=-1;
            if(op<3 ? ends.narrow!=NULL : ends.wide!=NULL) {
                for(size_t k=0;k<=len;++k)
                    if(op<3 ? ends.narrow==inputs[i]+k : ends.wide==wide+k) used=(int)k;
                if(used<3||used>32) return 6;
            }
            if(WEXITSTATUS(s)<128&&used<0) return 7;
            printf("%u %u %u %u %u %x %d %d\n",i,p,m,e,op,WEXITSTATUS(s),used,ends.returned);
        }
    }
    return munmap(shared,sizeof *shared)!=0;
}

#define _GNU_SOURCE
#include <assert.h>
#include <signal.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/time.h>
#include <ucontext.h>
static volatile sig_atomic_t pcs[16000], count;
static void sample(int sig, siginfo_t *info, void *data) {
    (void)sig; (void)info;
    if (count < 16000) {
        pcs[count] = (sig_atomic_t)((ucontext_t *)data)->uc_mcontext.gregs[REG_RIP];
        count++;
    }
}
int main(int argc,char **argv) {
    assert(argc == 2);
    struct sigaction sa = {.sa_sigaction = sample, .sa_flags = SA_SIGINFO};
    sigemptyset(&sa.sa_mask);
    assert(sigaction(SIGPROF,&sa,NULL)==0);
    const char *wide="3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651!";
    const char *exp="1.3750012345e-300!";
    const char *hex="0x1.abcdef012345p-10!";
    long double x=0;
    char *end=NULL;
    struct timeval tick={0,1000};
    assert(setitimer(ITIMER_PROF,&(struct itimerval){tick,tick},NULL)==0);
    switch(argv[1][0]) {
        case 'd': for(int i=0;i<2400000;i++) assert(strtod(wide,&end)==3.141592653589793 && *end=='!'); break;
        case 'w': for(int i=0;i<600000;i++) assert(strtold(wide,&end)==3.141592653589793238462643383279502884L && *end=='!'); break;
        case 'e': for(int i=0;i<160000;i++) assert(strtold(exp,&end)==1.3750012345e-300L && *end=='!'); break;
        case 'h': for(int i=0;i<32000000;i++) assert(sscanf(hex,"%La",&x)==1 && x==0x1.abcdef012345p-10L); break;
        case 't': for(int i=0;i<40000000;i++) assert(strtold(hex,&end)==0x1.abcdef012345p-10L && *end=='!'); break;
        case 'f': for(int i=0;i<5400000;i++) assert(sscanf("3.14159265!","%Lf",&x)==1 && x==3.14159265L); break;
        case 's': for(int i=0;i<5400000;i++) assert(strtold("3.14159265!",&end)==3.14159265L && *end=='!'); break;
        default: return 1;
    }
    assert(!setitimer(ITIMER_PROF,&(struct itimerval){0},NULL));
    for (int i=0; i<count; i++) printf("%x\n",(unsigned)pcs[i]);
    return 0;
}

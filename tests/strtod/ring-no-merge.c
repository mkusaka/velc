#include <errno.h>
#include <fenv.h>
#include <stdio.h>
#include <stdlib.h>
int main(void) {
    const char *cases[] = {"34000000000000000001862645150e-18!", "0x80000001.8p-16446!", "0x80000002.8p-16446!"};
    int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    for (unsigned j=0;j<sizeof cases/sizeof *cases;j++)
        for (unsigned i=0;i<4;i++) {
            fesetround(modes[i]); feclearexcept(FE_ALL_EXCEPT); errno=91;
            char *tail;
            volatile long double x=strtold(cases[j],&tail);
            int e=errno, flags=fetestexcept(FE_ALL_EXCEPT);
            printf("%s %u %La %d %d %s\n",cases[j],i,x,flags,e,tail);
        }
}

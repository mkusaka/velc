#include <errno.h>
#include <fenv.h>
#include <stdio.h>
#include <stdlib.h>
int main(void) {
    const char s[] = "34000000000000000001862645150e-18!";
    int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    for (unsigned i=0;i<4;i++) {
        fesetround(modes[i]); feclearexcept(FE_ALL_EXCEPT); errno=91;
        char *tail;
        long double x=strtold(s,&tail);
        int flags=fetestexcept(FE_ALL_EXCEPT);
        printf("%u %La %d %d %s\n",i,x,flags,errno,tail);
    }
}

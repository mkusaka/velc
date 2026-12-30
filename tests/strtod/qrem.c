#include <fenv.h>
#include <stdio.h>
extern int check_remainders(unsigned);
int main(void) {
    const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
    int total=0;
    for (unsigned i=0; i<4; i++) {
        if (fesetround(modes[i])) return 1;
        int n=check_remainders(i);
        if (n!=114*119*4*5*2) { printf("remainder check %u: %d\n",i,n); return 2; }
        total+=n;
    }
    printf("%d power remainders vs Q::fmod in 4 modes: identical bits, zero flags\n",total);
    return 0;
}

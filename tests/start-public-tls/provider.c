#include <stdint.h>
_Thread_local _Alignas(64) int cross_init=17;
_Thread_local int cross_zero;
static int init_ok;
__attribute__((constructor)) static void setup(void) {
    init_ok=(&cross_init!=&cross_zero && cross_init==17 && cross_zero==0);
    cross_zero=29;
}
int *provided(unsigned i){return i?&cross_zero:&cross_init;}
int provided_ready(void){return init_ok;}

#include <complex.h>
#include <math.h>
#include <stdio.h>
typedef union { long double complex c; long double v[2]; } Z;
int main(void) {
    Z z={.v={1000.0L,0.0L}}, r={.c=csinhl(z.c)};
    if (!isinf(r.v[0]) || r.v[0]<0 || r.v[1]!=0 || signbit(r.v[1]) || !isfinite(sinhl(z.v[0]))) return 1;
    puts("complex80 trig compatibility: csinhl(1000+i0) overflows, binary80 sinhl(1000) is finite");
    return 0;
}

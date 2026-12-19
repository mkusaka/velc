#include <complex.h>
#include <math.h>
#include <stdio.h>
typedef union { long double complex c; long double v[2]; } Z;
int main(void) {
    volatile long double t=0x1p-1200L;
    Z z={.v={t,-0.0L}}, a={.c=ctanl(z.c)}, b={.c=ctanhl(z.c)};
    if (!(tanl(t)>0 && tanhl(t)>0)) return 1;
    if (a.v[0]!=0 || signbit(a.v[0]) || a.v[1]!=0 || !signbit(a.v[1])) return 2;
    if (b.v[0]!=0 || signbit(b.v[0]) || b.v[1]!=0 || !signbit(b.v[1])) return 3;
    puts("complex80 tangent compatibility: ctanl and ctanhl lose the real 2^-1200 input but retain negative imaginary zero");
    return 0;
}

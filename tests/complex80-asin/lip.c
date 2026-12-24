#include <complex.h>
int main(void)
{
    volatile long double t=0.5L;
    long double complex z=casinhl(CMPLXL(0.0L,t));
    /* asinh(i*t)=i*asin(t); on this positive interior t, the phase is in (0,1). */
    return !(cimagl(z)>0.0L && cimagl(z)<1.0L);
}

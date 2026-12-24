#define _GNU_SOURCE
#include <complex.h>
#include <math.h>
#include <stdio.h>
int main(void) {
    const double complex u=csinh(CMPLX(712.0,0x1p-1000));
    const float complex v=csinf(CMPLXF(0x1p-100f,90.0f));
    if(!(isinf(creal(u)) && creal(u)>0 && isfinite(cimag(u)) && cimag(u)>0))return 1;
    if(!(isinf(cimagf(v)) && cimagf(v)>0 && isfinite(crealf(v)) && crealf(v)>0))return 2;
    puts("PASS csinh/csinf overflow-window leaves the attenuated component finite");
}

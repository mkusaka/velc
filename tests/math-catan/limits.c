#include <complex.h>
#include <math.h>
#include <stdio.h>
int main(void) {
 double complex pole=catan(CMPLX(0.0,1.0));
 double complex large=catan(CMPLX(0x1p600,0x1p600));
 double complex tiny=catan(CMPLX(0.0,0x1p-56));
 if (creal(pole)!=0 || !isinf(cimag(pole)) || cimag(pole)<0 ||
     !isnan(cimag(large)) || cimag(tiny)!=0) return 1;
 puts("PASS catan pinned pole, large-input NaN and tiny cancellation limits");
}

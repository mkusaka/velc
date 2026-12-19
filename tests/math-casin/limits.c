#include <complex.h>
#include <math.h>
#include <stdio.h>
int main(void) {
 double complex a=cacosh(CMPLX(-2.0,0.0)), b=cacosh(CMPLX(-2.0,-0.0));
 double complex c=casin(CMPLX(0x1p600,0x1p600));
 if (!(cimag(a)>0 && cimag(b)<0) || !isinf(cimag(c))) return 1;
 puts("PASS casin large finite overflow and cacosh upper/lower signed-zero branch cuts");
}

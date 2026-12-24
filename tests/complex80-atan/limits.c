#include <complex.h>
#include <math.h>
#include <stdio.h>
typedef union { long double complex c; long double v[2]; } Z;
int main(void) {
 volatile long double t=0x1p-200L;
 Z z={.v={t,0.0L}}, v={.c=catanl(z.c)};
 if (v.v[0]!=0 || signbit(v.v[0]) || v.v[1]!=0 || !(atanl(t)>0)) return 1;
 puts("complex80 inverse tangent: positive real 2^-200 rounds to zero through CMPLXF");
 return 0;
}

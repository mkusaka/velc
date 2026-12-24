#include <complex.h>
#include <math.h>
#include <stdio.h>
typedef union { long double complex c; long double v[2]; } Z;
int main(void) {
 volatile long double t=0x1p600L;
 Z z={.v={t,0.0L}}, v={.c=casinl(z.c)};
 if (!isfinite(acoshl(t)) || isfinite(v.v[1])) return 1;
 puts("complex80 inverse sine: casinl at real 2^600 has a nonfinite imaginary component across the pinned csqrtl narrowing");
 return 0;
}

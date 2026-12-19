#include <complex.h>
#include <math.h>
#include <stdio.h>
typedef union {long double complex c; long double v[2];} Z;
int main(void) {
 Z p={.v={-2.0L,0.0L}}, m={.v={-2.0L,-0.0L}}, h={.v={0x1p600L,0.0L}};
 Z a={.c=cacoshl(p.c)}, b={.c=cacoshl(m.c)}, c={.c=cacosl(h.c)};
 if (!(a.v[1]>0 && b.v[1]<0 && a.v[1]==-b.v[1])) return 1;
 if (!isfinite(acoshl(h.v[0])) || isfinite(c.v[1])) return 2;
 puts("complex80 inverse cosine: negative imaginary zero selects the lower cut; casinl narrowing yields nonfinite at real 2^600");
 return 0;
}

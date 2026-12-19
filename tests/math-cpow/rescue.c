#define _GNU_SOURCE
#include <complex.h>
#include <stdint.h>
#include <math.h>
#include <stdio.h>
typedef union {double complex v;uint64_t u[2];} Z;
typedef union {float complex v;uint32_t u[2];} F;
int main(void){
 Z z={.v=CMPLX(0.5,0.25)},w={.v=CMPLX(INFINITY,NAN)},result;
 F f={.v=CMPLXF(0.5f,0.25f)},g={.v=CMPLXF(INFINITY,NAN)},out;
 result.v=cpow(z.v,w.v);out.v=cpowf(f.v,g.v);
 if(result.u[0]||result.u[1]||out.u[0]||out.u[1])return 1;
 puts("PASS cpow infinity/NaN recovery produces complex positive zero in both widths");
}

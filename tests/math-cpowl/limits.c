#include <complex.h>
#include <math.h>
#include <stdio.h>
int main(void){
 long double complex a=cpowl(CMPLXL(0x1p1000L,0),CMPLXL(2,0));
 long double complex b=cpowl(CMPLXL(0x1p2000L,0),CMPLXL(0.5L,0));
 if(!isinf(creall(a))||cimagl(a)!=0||!isfinite(creall(b))||
    !(creall(b)>0x1p999L&&creall(b)<0x1p1001L)||cimagl(b)!=0) return 1;
 puts("PASS cpowl full-width base survives to logarithm, final exponential narrows");
}

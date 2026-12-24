#ifndef VELC_MATH_H
#define VELC_MATH_H
#include <features.h>
#define NAN __builtin_nanf("")
#define INFINITY __builtin_inff()
#define HUGE_VALF INFINITY
#define HUGE_VAL ((double)INFINITY)
#define HUGE_VALL ((long double)INFINITY)
#define FP_NAN 0
#define FP_INFINITE 1
#define FP_ZERO 2
#define FP_SUBNORMAL 3
#define FP_NORMAL 4
#define FP_ILOGBNAN (-1-0x7fffffff)
#define FP_ILOGB0 FP_ILOGBNAN
__VELC_BEGIN
double floor(double);
double nan(const char *);
float nanf(const char *);
long double nanl(const char *);
double atan(double);
float atanf(float);
long double atanl(long double);
float atan2f(float, float);
long double atan2l(long double, long double);
float tanf(float);
long double tanl(long double);
float asinf(float);
long double asinl(long double);
float acosf(float);
long double acosl(long double);
double atan2(double,double);
double scalbn(double,int);
float scalbnf(float,int);
float scalblnf(float,long);
float ldexpf(float,int);
long double scalbnl(long double,int);
double scalbln(double,long);
long double scalblnl(long double,long);
double ldexp(double,int);
long double ldexpl(long double,int);
double lgamma(double);
float lgammaf(float);
long double lgammal(long double);
#ifdef _GNU_SOURCE
long double lgammal_r(long double, int *);
#endif
#if defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
extern int signgam;
#endif
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
double lgamma_r(double, int *);
float lgammaf_r(float, int *);
#endif
long double copysignl(long double,long double);
int __signbitl(long double);
int __fpclassifyl(long double);
double sqrt(double);
double pow(double, double);
float powf(float, float);
long double powl(long double, long double);
float sqrtf(float);
double hypot(double, double);
float hypotf(float, float);
#if defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
double j0(double);
double y0(double);
double j1(double);
double y1(double);
double jn(int, double);
double yn(int, double);
#endif
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
float j0f(float);
float y0f(float);
float j1f(float);
float y1f(float);
float jnf(int, float);
float ynf(int, float);
#endif
double cbrt(double);
float cbrtf(float);
long double cbrtl(long double);
double sinh(double);
float sinhf(float);
long double sinhl(long double);
double cosh(double);
float coshf(float);
long double coshl(long double);
double tanh(double);
float tanhf(float);
long double tanhl(long double);
long double tgammal(long double);
double fmax(double, double);
float fmaxf(float, float);
long double fmaxl(long double, long double);
double fmin(double, double);
float fminf(float, float);
long double fminl(long double, long double);
double fdim(double, double);
float fdimf(float, float);
long double fdiml(long double, long double);
double remquo(double, double, int *);
float remquof(float, float, int *);
long double remquol(long double, long double, int *);
double remainder(double, double);
float remainderf(float, float);
long double remainderl(long double, long double);
double drem(double, double);
float dremf(float, float);
double asinh(double);
float asinhf(float);
long double asinhl(long double);
double acosh(double);
float acoshf(float);
long double acoshl(long double);
double atanh(double);
float atanhf(float);
long double atanhl(long double);
double expm1(double);
float expm1f(float);
double log1p(double);
float log1pf(float);
float sinf(float);
long double sinl(long double);
float cosf(float);
long double cosl(long double);
float expf(float);
float logf(float);
double sin(double);
double tan(double);
double asin(double);
double acos(double);
double cos(double);
#ifdef _GNU_SOURCE
void sincos(double, double *, double *);
void sincosf(float, float *, float *);
void sincosl(long double, long double *, long double *);
#endif
double exp(double);
#ifdef _GNU_SOURCE
double significand(double);
float significandf(float);
#endif
#ifdef _GNU_SOURCE
double scalb(double, double);
float scalbf(float, float);
#endif
#ifdef _GNU_SOURCE
double exp10(double);
float exp10f(float);
long double exp10l(long double);
double pow10(double);
float pow10f(float);
long double pow10l(long double);
#endif
double fma(double, double, double);
float fmaf(float,float,float);
long double fmal(long double, long double, long double);
double exp2(double);
float exp2f(float);
double log(double);
double log2(double);
float log2f(float);
double log10(double);
float log10f(float);
double fmod(double, double);
float fmodf(float, float);
long double fmodl(long double, long double);
double ceil(double);
double trunc(double);
double round(double);
double rint(double);
double nearbyint(double);
float floorf(float);
float ceilf(float);
float truncf(float);
float roundf(float);
float rintf(float);
long lrint(double);
long lrintf(float);
long long llrint(double);
long long llrintf(float);
long lround(double);
long lroundf(float);
long long llround(double);
long long llroundf(float);
int ilogb(double);
int ilogbf(float);
double logb(double);
float logbf(float);
float nearbyintf(float);
double nextafter(double, double);
float nextafterf(float, float);
double nexttoward(double, long double);
float nexttowardf(float, long double);
long double nextafterl(long double, long double);
long double nexttowardl(long double, long double);
double frexp(double, int *);
float frexpf(float, int *);
double modf(double, double *);
float modff(float, float *);
double fabs(double);
float fabsf(float);
double copysign(double, double);
float copysignf(float, float);
int __signbit(double);
int __signbitf(float);
int __fpclassify(double);
int __fpclassifyf(float);
#ifdef __VELC_EXT
int finite(double);
int finitef(float);
#endif
long double fabsl(long double);
long double sqrtl(long double);
long double rintl(long double);
long double floorl(long double);
long double ceill(long double);
long double truncl(long double);
long lrintl(long double);
long long llrintl(long double);
long double frexpl(long double, int *);
long double modfl(long double, long double *);
long double logl(long double);
double tgamma(double);
float tgammaf(float);
int ilogbl(long double);
long double logbl(long double);
long double log2l(long double);
long double log10l(long double);
long double log1pl(long double);
long double hypotl(long double, long double);
long double expl(long double);
long double exp2l(long double);
long double expm1l(long double);
double erf(double);
float erff(float);
long double erfl(long double);
double erfc(double);
float erfcf(float);
long double erfcl(long double);
long double roundl(long double);
long double nearbyintl(long double);
long lroundl(long double);
long long llroundl(long double);
__VELC_END
/* No implicit binary80 narrowing. Only the requested binary32/64 SDK subset. */
#if !defined(__cplusplus) && defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
#define fpclassify(x) _Generic((x), float: __fpclassifyf, double: __fpclassify)(x)
#define signbit(x) _Generic((x), float: __signbitf, double: __signbit)(x)
#define isfinite(x) (fpclassify(x)>FP_INFINITE)
#define isinf(x) (fpclassify(x)==FP_INFINITE)
#define isnan(x) (fpclassify(x)==FP_NAN)
#define isnormal(x) (fpclassify(x)==FP_NORMAL)
#endif
#endif

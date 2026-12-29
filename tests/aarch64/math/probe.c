// Differential probe for float/double math and <fenv.h> on AArch64.
//
// The object built from this file is linked twice: against musl alone, and
// with the component objects placed first. Each program writes one record per
// call, and compare.py compares the two streams. Mode changes and flag reads
// use FPCR/FPSR directly, so the harness does not depend on the fenv functions
// under test.
#define _GNU_SOURCE
#include <complex.h>
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef float f32;
typedef double f64;
typedef float _Complex c32;
typedef double _Complex c64;
double exp10(double), pow10(double), drem(double, double), scalb(double, double);
float exp10f(float), pow10f(float), dremf(float, float), scalbf(float, float);
int __fpclassify(double), __fpclassifyf(float), __signbit(double), __signbitf(float);
int __flt_rounds(void);

struct record {
	uint64_t r[2];
	uint64_t in[4];
	int64_t aux;
	uint32_t flags, pad;
};
static struct record buf[4096];
static size_t used;
static void flush(void)
{
	// Fail a short write without pulling the signal implementation into the math probe.
	if (fwrite(buf, sizeof *buf, used, stdout) != used) _Exit(EXIT_FAILURE);
	used = 0;
}
static uint64_t bd(f64 x) { uint64_t b; memcpy(&b, &x, 8); return b; }
static uint32_t bf(f32 x) { uint32_t b; memcpy(&b, &x, 4); return b; }
static f64 db(uint64_t b) { f64 x; memcpy(&x, &b, 8); return x; }
static f32 fb(uint32_t b) { f32 x; memcpy(&x, &b, 4); return x; }

static uint64_t saved;
static uint64_t modes[4] = {0, 0x400000, 0x800000, 0xc00000};
static inline void begin(int m)
{
	__asm__ volatile("mrs %0, fpcr" : "=r"(saved));
	__asm__ volatile("msr fpcr, %0" :: "r"(modes[m]) : "memory");
	__asm__ volatile("msr fpsr, xzr" ::: "memory");
}
static inline uint32_t end(void)
{
	uint64_t s;
	__asm__ volatile("mrs %0, fpsr" : "=r"(s) :: "memory");
	__asm__ volatile("msr fpcr, %0" :: "r"(saved) : "memory");
	return s & 0x9f; // cumulative exceptions, including input denormal
}

static uint64_t state;
static uint64_t rnd(void)
{
	uint64_t z = (state += 0x9e3779b97f4a7c15u);
	z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9u;
	z = (z ^ z >> 27) * 0x94d049bb133111ebu;
	return z ^ z >> 31;
}

// Values around which the implementations change route, plus IEEE extremes.
static const f64 seeds[] = {
	0, 0x1p-1074, 0x1p-1050, 0x1p-1022, 0x1p-1000, 0x1p-537, 0x1p-150, 0x1p-149,
	0x1p-127, 0x1p-126, 0x1p-70, 0x1p-54, 0x1p-53, 0x1p-52, 0x1p-32, 0x1p-29,
	0x1p-28, 0x1p-27, 0x1p-26, 0x1p-25, 0x1p-24, 0x1p-20, 0x1p-13, 0x1p-12, 0x1p-7,
	0.125, 0.23, 0.25, 0.3465735902799727, 0.41, 0.4375, 0.5, 0.6875, 0.7316,
	0.785398163397448, 0.84375, 0.9, 1, 1.0397207708399179, 1.1, 1.1875, 1.23, 1.25,
	1.4142135623730951, 1.46163214496836, 1.5, 1.5707963267948966, 1.7316, 2, 2.4375,
	2.5, 2.857, 3, 3.141592653589793, 3.5, 4, 4.547, 4.71238898038469, 5, 6,
	6.283185307179586, 7, 8, 9.5, 10, 15, 16, 17, 20, 21, 22, 23, 24, 28, 32, 33, 34,
	35.04, 38.5, 44, 45, 50, 64, 86, 87.33, 88.02, 88.72283905206835, 89.4159,
	96, 100, 103.97, 104, 126, 127, 128, 129, 149, 150, 151, 170, 171.62, 172, 184,
	185, 192, 255, 256, 308.2547, 323.3, 324, 512, 708.39, 709.782712893384, 710.4758,
	745.1332, 746, 1000, 1022, 1023, 1024, 1074, 1075, 1076, 1455, 4096, 65536,
	0x1p20 * 1.5707963267948966, 0x1p23, 0x1p23 + 1, 0x1p24, 0x1p28, 0x1p30, 0x1p31,
	0x1p32, 0x1p52, 0x1p52 + 1, 0x1p53, 0x1p58, 0x1p63, 0x1p64, 0x1p66, 0x1p100,
	0x1p120, 0x1.fffffep127, 0x1p128, 0x1p302, 0x1p511, 0x1p600, 0x1p1022,
	0x1.fffffffffffffp1023, INFINITY,
};
#define NSEED (sizeof seeds / sizeof *seeds)
#define NSPD (NSEED * 6 + 8)
static f64 spd[NSPD];
static f32 spf[NSPD];
static void setup(void)
{
	static const uint64_t nd[4] = {0x7ff8000000000000, 0x7ff8000000001234,
		0x7ff0000000000001, 0x7ff4000000005678};
	static const uint32_t nf[4] = {0x7fc00000, 0x7fc01234, 0x7f800001, 0x7fa05678};
	size_t n = 0;
	for (size_t i = 0; i < NSEED; i++)
		for (int d = -1; d <= 1; d++)
			for (int s = 0; s < 2; s++, n++) {
				uint64_t b = bd(seeds[i]);
				uint32_t c = bf((f32)seeds[i]);
				if ((b || d >= 0) && !(isinf(seeds[i]) && d > 0)) b += d;
				if ((c || d >= 0) && !(c == 0x7f800000 && d > 0)) c += d;
				spd[n] = db(b | (uint64_t)s << 63);
				spf[n] = fb(c | (uint32_t)s << 31);
			}
	for (int i = 0; i < 4; i++)
		for (int s = 0; s < 2; s++, n++) {
			spd[n] = db(nd[i] | (uint64_t)s << 63);
			spf[n] = fb(nf[i] | (uint32_t)s << 31);
		}
}
// Four strata: any encoding, a wide exponent band, a uniform range, near one.
static f64 rd(void)
{
	uint64_t r = rnd(), k = rnd();
	switch (k & 3) {
	case 0: return db(r);
	case 1: return db((r & 0x800fffffffffffff) | (uint64_t)(1023 - 40 + (k >> 8) % 80) << 52);
	case 2: return ((int64_t)r * 0x1p-63) * (f64[]){1, 10, 100, 1000}[k >> 2 & 3];
	default: return db((r & 0x800fffffffffffff) | (uint64_t)(1023 - 4 + (k >> 8) % 8) << 52);
	}
}
static f32 rf(void)
{
	uint32_t r = rnd();
	uint64_t k = rnd();
	switch (k & 3) {
	case 0: return fb(r);
	case 1: return fb((r & 0x807fffff) | (uint32_t)(127 - 30 + (k >> 8) % 60) << 23);
	case 2: return ((int32_t)r * 0x1p-31) * (f64[]){1, 10, 100, 1000}[k >> 2 & 3];
	default: return fb((r & 0x807fffff) | (uint32_t)(127 - 4 + (k >> 8) % 8) << 23);
	}
}

static size_t nrand;
#define REC(R0, R1, AUX, ...) do { \
	struct record rec_ = {{(R0), (R1)}, {__VA_ARGS__}, (AUX), fl, 0}; \
	buf[used++] = rec_; if (used == sizeof buf / sizeof *buf) flush(); \
} while (0)
#define CALL(m, expr) do { begin(m); expr; fl = end(); } while (0)

// Case generators. Unary runs all specials; binary the reduced cross product.
#define UNARY(T, sp, rn, ...) \
	for (int m = 0; m < 4; m++) \
		for (size_t i = 0; i < NSPD + nrand; i++) { \
			volatile T vx = i < NSPD ? sp[i] : rn(); T x = vx; uint32_t fl; __VA_ARGS__ \
		}
#define BINARY(T, sp, rn, ...) \
	for (int m = 0; m < 4; m++) \
		for (size_t i = 0; i < 96 * 96 + nrand; i++) { \
			T x, y; uint32_t fl; \
			if (i < 96 * 96) { x = pick_##T(i / 96); y = pick_##T(i % 96); } \
			else { x = rn(); y = rn(); if (i % 8 == 0) y = x; \
				if (i % 8 == 1) y = near_##T(x); } \
			volatile T vx = x, vy = y; x = vx; y = vy; __VA_ARGS__ \
		}
static const uint8_t picks[44] = {0, 1, 3, 4, 9, 13, 21, 25, 27, 31, 37, 38, 42, 45,
	46, 48, 50, 52, 53, 55, 58, 62, 64, 66, 73, 80, 84, 93, 98, 104, 107, 112, 116,
	122, 124, 126, 129, 134, 136, 139, 141, 142, 143, 144};
static f64 pick_f64(size_t k) { return k < 88 ? spd[(picks[k / 2] % NSEED) * 6 + 2 + k % 2] : spd[NSEED * 6 + k - 88]; }
static f32 pick_f32(size_t k) { return k < 88 ? spf[(picks[k / 2] % NSEED) * 6 + 2 + k % 2] : spf[NSEED * 6 + k - 88]; }
static f64 near_f64(f64 x) { return db(bd(x) + (rnd() & 7) - 3); }
static f32 near_f32(f32 x) { return fb(bf(x) + (rnd() & 7) - 3); }

#define D_D(n) static void t_##n(void) { UNARY(f64, spd, rd, { f64 r; CALL(m, r = n(x)); REC(bd(r), 0, 0, bd(x)); }) }
#define F_F(n) static void t_##n(void) { UNARY(f32, spf, rf, { f32 r; CALL(m, r = n(x)); REC(bf(r), 0, 0, bf(x)); }) }
#define L_D(n) static void t_##n(void) { UNARY(f64, spd, rd, { long long r; CALL(m, r = n(x)); REC(r, 0, 0, bd(x)); }) }
#define L_F(n) static void t_##n(void) { UNARY(f32, spf, rf, { long long r; CALL(m, r = n(x)); REC(r, 0, 0, bf(x)); }) }
#define D_DD(n) static void t_##n(void) { BINARY(f64, spd, rd, { f64 r; CALL(m, r = n(x, y)); REC(bd(r), 0, 0, bd(x), bd(y)); }) }
#define F_FF(n) static void t_##n(void) { BINARY(f32, spf, rf, { f32 r; CALL(m, r = n(x, y)); REC(bf(r), 0, 0, bf(x), bf(y)); }) }
#define EACH_D(X) X(acos) X(acosh) X(asin) X(asinh) X(atan) X(atanh) X(cbrt) X(ceil) X(cos) \
	X(cosh) X(erf) X(erfc) X(exp) X(exp10) X(exp2) X(expm1) X(fabs) X(floor) X(j0) X(j1) \
	X(log) X(log10) X(log1p) X(log2) X(logb) X(nearbyint) X(pow10) X(rint) X(round) X(significand) X(sin) \
	X(sinh) X(sqrt) X(tan) X(tanh) X(tgamma) X(trunc) X(y0) X(y1)
#define EACH_F(X) X(acosf) X(acoshf) X(asinf) X(asinhf) X(atanf) X(atanhf) X(cbrtf) X(ceilf) \
	X(cosf) X(coshf) X(erff) X(erfcf) X(expf) X(exp10f) X(exp2f) X(expm1f) X(fabsf) \
	X(floorf) X(j0f) X(j1f) X(logf) X(log10f) X(log1pf) X(log2f) X(logbf) X(nearbyintf) \
	X(pow10f) X(rintf) X(roundf) X(significandf) X(sinf) X(sinhf) X(sqrtf) X(tanf) X(tanhf) X(tgammaf) \
	X(truncf) X(y0f) X(y1f)
#define EACH_LD(X) X(lrint) X(llrint) X(lround) X(llround) X(ilogb) X(finite) X(__fpclassify) X(__signbit)
#define EACH_LF(X) X(lrintf) X(llrintf) X(lroundf) X(llroundf) X(ilogbf) X(finitef) X(__fpclassifyf) X(__signbitf)
#define EACH_DD(X) X(atan2) X(copysign) X(drem) X(fdim) X(fmax) X(fmin) X(fmod) X(hypot) \
	X(nextafter) X(pow) X(remainder) X(scalb)
#define EACH_FF(X) X(atan2f) X(copysignf) X(dremf) X(fdimf) X(fmaxf) X(fminf) X(fmodf) \
	X(hypotf) X(nextafterf) X(powf) X(remainderf) X(scalbf)
EACH_D(D_D) EACH_F(F_F) EACH_LD(L_D) EACH_LF(L_F) EACH_DD(D_DD) EACH_FF(F_FF)

// Integer second operand: small, boundary and arbitrary counts.
static int count(size_t i)
{
	static const int k[] = {0, 1, -1, 2, -2, 3, 23, -24, 52, -53, 126, -126, 127, -127,
		128, 149, -149, -150, 254, 381, -382, 1022, -1022, 1023, -1023, 1024, 1074,
		-1074, -1075, 2046, 2099, -2098, 3069, -3070, INT32_MAX, INT32_MIN};
	uint64_t r = rnd();
	return i % 3 == 0 ? k[r % 36] : i % 3 == 1 ? (int)(r % 4400) - 2200 : i % 9 == 2 ? (int)r : (int)(r % 400) - 200;
}
#define D_DI(n, I) static void t_##n(void) { UNARY(f64, spd, rd, { I k = count(i); f64 r; CALL(m, r = n(x, k)); REC(bd(r), 0, 0, bd(x), k); }) }
#define F_FI(n, I) static void t_##n(void) { UNARY(f32, spf, rf, { I k = count(i); f32 r; CALL(m, r = n(x, k)); REC(bf(r), 0, 0, bf(x), k); }) }
D_DI(scalbn, int) D_DI(ldexp, int) F_FI(scalbnf, int) F_FI(ldexpf, int)
static long wide(size_t i) { long k = count(i); return i % 11 == 5 ? (long)rnd() : k; }
#define count wide
D_DI(scalbln, long) F_FI(scalblnf, long)
#undef count
static int order(size_t i)
{
	uint64_t r = rnd();
	return i % 97 == 0 ? (int[]){1000, -1000, 5000, -5001}[r & 3] : (int)(r % 81) - 40;
}
#define D_ID(n) static void t_##n(void) { UNARY(f64, spd, rd, { int k = order(i); if (fabs(x) > 1e5 && fabs(x) < 0x1p300 && k > 40) k = 40; f64 r; CALL(m, r = n(k, x)); REC(bd(r), 0, 0, bd(x), k); }) }
#define F_IF(n) static void t_##n(void) { UNARY(f32, spf, rf, { int k = order(i); f32 r; CALL(m, r = n(k, x)); REC(bf(r), 0, 0, bf(x), k); }) }
D_ID(jn) D_ID(yn) F_IF(jnf) F_IF(ynf)

static void t_fma(void) { BINARY(f64, spd, rd, { f64 z = i % 5 ? rd() : -(x * y), r; if (i % 3 == 0) z = pick_f64(rnd() % 96); CALL(m, r = fma(x, y, z)); REC(bd(r), 0, 0, bd(x), bd(y), bd(z)); }) }
static void t_fmaf(void) { BINARY(f32, spf, rf, { f32 z = i % 5 ? rf() : -(x * y), r; if (i % 3 == 0) z = pick_f32(rnd() % 96); CALL(m, r = fmaf(x, y, z)); REC(bf(r), 0, 0, bf(x), bf(y), bf(z)); }) }
static void t_remquo(void) { BINARY(f64, spd, rd, { f64 r; int q = 77; CALL(m, r = remquo(x, y, &q)); REC(bd(r), 0, q, bd(x), bd(y)); }) }
static void t_remquof(void) { BINARY(f32, spf, rf, { f32 r; int q = 77; CALL(m, r = remquof(x, y, &q)); REC(bf(r), 0, q, bf(x), bf(y)); }) }
static void t_frexp(void) { UNARY(f64, spd, rd, { f64 r; int e = 77; CALL(m, r = frexp(x, &e)); REC(bd(r), 0, e, bd(x)); }) }
static void t_frexpf(void) { UNARY(f32, spf, rf, { f32 r; int e = 77; CALL(m, r = frexpf(x, &e)); REC(bf(r), 0, e, bf(x)); }) }
static void t_modf(void) { UNARY(f64, spd, rd, { f64 r, p = 77; CALL(m, r = modf(x, &p)); REC(bd(r), bd(p), 0, bd(x)); }) }
static void t_modff(void) { UNARY(f32, spf, rf, { f32 r, p = 77; CALL(m, r = modff(x, &p)); REC(bf(r), bf(p), 0, bf(x)); }) }
static void t_sincos(void) { UNARY(f64, spd, rd, { f64 s, c; CALL(m, sincos(x, &s, &c)); REC(bd(s), bd(c), 0, bd(x)); }) }
static void t_sincosf(void) { UNARY(f32, spf, rf, { f32 s, c; CALL(m, sincosf(x, &s, &c)); REC(bf(s), bf(c), 0, bf(x)); }) }
static void t_lgamma(void) { UNARY(f64, spd, rd, { f64 r; signgam = 7; CALL(m, r = lgamma(x)); REC(bd(r), 0, signgam, bd(x)); }) }
static void t_lgammaf(void) { UNARY(f32, spf, rf, { f32 r; signgam = 7; CALL(m, r = lgammaf(x)); REC(bf(r), 0, signgam, bf(x)); }) }
static void t_lgamma_r(void) { UNARY(f64, spd, rd, { f64 r; int s = 7; CALL(m, r = lgamma_r(x, &s)); REC(bd(r), 0, s, bd(x)); }) }
static void t_lgammaf_r(void) { UNARY(f32, spf, rf, { f32 r; int s = 7; CALL(m, r = lgammaf_r(x, &s)); REC(bf(r), 0, s, bf(x)); }) }

#define Z_Z(n) static void t_##n(void) { BINARY(f64, spd, rd, { c64 r, z = CMPLX(x, y); CALL(m, r = n(z)); REC(bd(__real__ r), bd(__imag__ r), 0, bd(x), bd(y)); }) }
#define W_W(n) static void t_##n(void) { BINARY(f32, spf, rf, { c32 r, z = CMPLXF(x, y); CALL(m, r = n(z)); REC(bf(__real__ r), bf(__imag__ r), 0, bf(x), bf(y)); }) }
#define D_Z(n) static void t_##n(void) { BINARY(f64, spd, rd, { f64 r; c64 z = CMPLX(x, y); CALL(m, r = n(z)); REC(bd(r), 0, 0, bd(x), bd(y)); }) }
#define F_W(n) static void t_##n(void) { BINARY(f32, spf, rf, { f32 r; c32 z = CMPLXF(x, y); CALL(m, r = n(z)); REC(bf(r), 0, 0, bf(x), bf(y)); }) }
#define EACH_Z(X) X(cacos) X(cacosh) X(casin) X(casinh) X(catan) X(catanh) X(ccos) X(ccosh) \
	X(cexp) X(clog) X(conj) X(cproj) X(csin) X(csinh) X(csqrt) X(ctan) X(ctanh)
#define EACH_W(X) X(cacosf) X(cacoshf) X(casinf) X(casinhf) X(catanf) X(catanhf) X(ccosf) \
	X(ccoshf) X(cexpf) X(clogf) X(conjf) X(cprojf) X(csinf) X(csinhf) X(csqrtf) X(ctanf) X(ctanhf)
#define EACH_DZ(X) X(cabs) X(carg)
#define EACH_FW(X) X(cabsf) X(cargf)
EACH_Z(Z_Z) EACH_W(W_W) EACH_DZ(D_Z) EACH_FW(F_W)
// <complex.h> may expand these to builtins; take the library functions.
static double (*volatile p_creal)(c64) = (creal), (*volatile p_cimag)(c64) = (cimag);
static float (*volatile p_crealf)(c32) = (crealf), (*volatile p_cimagf)(c32) = (cimagf);
static void t_creal(void) { BINARY(f64, spd, rd, { f64 r, s; c64 z = CMPLX(x, y); CALL(m, (r = p_creal(z), s = p_cimag(z))); REC(bd(r), bd(s), 0, bd(x), bd(y)); }) }
static void t_crealf(void) { BINARY(f32, spf, rf, { f32 r, s; c32 z = CMPLXF(x, y); CALL(m, (r = p_crealf(z), s = p_cimagf(z))); REC(bf(r), bf(s), 0, bf(x), bf(y)); }) }
static void t_cpow(void) { BINARY(f64, spd, rd, { f64 u = rnd() & 1 ? rd() : pick_f64(rnd() % 96), v = rnd() & 1 ? rd() : pick_f64(rnd() % 96); c64 r; c64 z = CMPLX(x, y); c64 w = CMPLX(u, v); CALL(m, r = cpow(z, w)); REC(bd(__real__ r), bd(__imag__ r), 0, bd(x), bd(y), bd(u), bd(v)); }) }
static void t_cpowf(void) { BINARY(f32, spf, rf, { f32 u = rnd() & 1 ? rf() : pick_f32(rnd() % 96), v = rnd() & 1 ? rf() : pick_f32(rnd() % 96); c32 r; c32 z = CMPLXF(x, y); c32 w = CMPLXF(u, v); CALL(m, r = cpowf(z, w)); REC(bf(__real__ r), bf(__imag__ r), 0, bf(x), bf(y), bf(u), bf(v)); }) }

static void t_rand48(void)
{
	for (int m = 0; m < 4; m++) {
		uint32_t fl = 0;
		unsigned short s[3] = {1, 2, 3}, l[7] = {9, 8, 7, 0xe66d, 0xdeec, 5, 11};
		for (int i = 0; i < 4000; i++) {
			f64 a, b; long c, d, e, f;
			if (i % 500 == 0) srand48(rnd());
			if (i % 700 == 699) lcong48(l);
			if (i % 900 == 899) { unsigned short *o = seed48(s); REC(o[0], o[1], o[2], i); }
			CALL(m, (a = drand48(), b = erand48(s)));
			c = lrand48(); d = nrand48(s); e = mrand48(); f = jrand48(s);
			REC(bd(a), bd(b), s[0], c, d, e, f);
		}
	}
	for (int m = 0; m < 4; m++) {
		// Seeds whose next state is zero, so the result is an exact zero.
		unsigned short s[3] = {0, 0, 0}; uint32_t fl; f64 a;
		unsigned short l[7] = {0, 0, 0, 0, 0, 0, 0};
		lcong48(l);
		CALL(m, a = erand48(s));
		REC(bd(a), 0, 0, m);
	}
}
static void t_rand(void)
{
	uint32_t fl = 0;
	for (int i = 0; i < 16000; i++) {
		unsigned seed = rnd(), next = seed;
		int a, b, c;
		if (i % 100 == 0 && i) srand(seed);
		a = rand(); b = rand_r(&next); c = rand();
		REC(a, b, c, seed, next);
	}
}
static void t_nan(void)
{
	uint32_t fl;
	static const char *const tags[] = {"", "1", "0x1234", "junk"};
	for (int i = 0; i < 4; i++) {
		f64 a; f32 b;
		CALL(0, (a = (nan)(tags[i]), b = (nanf)(tags[i])));
		REC(bd(a), bf(b), 0, i);
	}
}
static uint32_t cr(void) { uint64_t v; __asm__ volatile("mrs %0, fpcr" : "=r"(v) :: "memory"); return v; }
static uint32_t sr(void) { uint64_t v; __asm__ volatile("mrs %0, fpsr" : "=r"(v) :: "memory"); return v; }
static void t_fenv(void)
{
	static const int rm[] = {0, 0x400000, 0x800000, 0xc00000, 1, 0x400, 0x400001, 0x1000000, -1};
	uint32_t fl = 0;
	for (int m = 0; m < 9; m++) {
		__asm__ volatile("msr fpsr, xzr");
		int a = fesetround(rm[m]), b = fegetround(), c = __flt_rounds();
		uint32_t x = cr();
		__asm__ volatile("msr fpcr, xzr");
		REC(a, b, c, x, rm[m]);
	}
	for (int m = 0; m < 9; m++)
		for (int s = 0; s < 32; s++)
			for (int k = -1; k < 65; k++) {
				uint64_t w = s | 0x80 | 0x8000000;
				fexcept_t e = 0xdead; fenv_t v = {5, 6};
				int a, b, c, d; uint32_t x, y;
#define SET() __asm__ volatile("msr fpcr, %0\n\tmsr fpsr, %1" :: "r"(modes[m & 3] | (m & 4 ? 0x1000000ull : 0)), "r"(w) : "memory")
				SET(); a = feclearexcept(k); x = sr(); b = feraiseexcept(k); y = sr();
				REC(x, y, a, b, k, s);
				SET(); a = fetestexcept(k); b = fegetexceptflag(&e, k); x = sr();
				REC(a, b, e, x, k, s);
				SET(); e = k; b = fesetexceptflag(&e, 31 & (k * 7)); x = sr();
				REC(b, x, 0, 0, k, s);
				SET(); a = fegetenv(&v); x = cr();
				REC(v.__fpcr, v.__fpsr, a, x, k, s);
				c = feholdexcept(&v); x = sr(); y = cr();
				REC(x, y, c, v.__fpcr, v.__fpsr);
				__asm__ volatile("msr fpsr, %0" :: "r"((uint64_t)(k & 31)));
				d = feupdateenv(&v); x = sr(); y = cr();
				REC(x, y, d, k, s);
				d = fesetenv(FE_DFL_ENV); x = sr(); y = cr();
				REC(x, y, d, k, s);
				d = fesetenv(&v); x = sr(); y = cr();
				REC(x, y, d, k, s);
				SET(); d = feupdateenv(FE_DFL_ENV); x = sr(); y = cr();
				REC(x, y, d, k, s);
				__asm__ volatile("msr fpcr, xzr\n\tmsr fpsr, xzr");
			}
}

struct test { const char *name; void (*run)(void); };
#define T(n) {#n, t_##n},
static const struct test tests[] = {
	EACH_D(T) EACH_F(T) EACH_LD(T) EACH_LF(T) EACH_DD(T) EACH_FF(T)
	T(scalbn) T(ldexp) T(scalbln) T(scalbnf) T(ldexpf) T(scalblnf) T(jn) T(yn) T(jnf) T(ynf)
	T(fma) T(fmaf) T(remquo) T(remquof) T(frexp) T(frexpf) T(modf) T(modff) T(sincos)
	T(sincosf) T(lgamma) T(lgammaf) T(lgamma_r) T(lgammaf_r)
	EACH_Z(T) EACH_W(T) EACH_DZ(T) EACH_FW(T) T(creal) T(crealf) T(cpow) T(cpowf)
	T(rand48) T(rand) T(nan) T(fenv)
};

int main(int argc, char **argv)
{
	size_t n = sizeof tests / sizeof *tests;
	if (argc == 1) {
		for (size_t i = 0; i < n; i++) puts(tests[i].name);
		return 0;
	}
	if (argc != 4) return 2;
	nrand = strtoul(argv[2], 0, 10);
	setup();
	for (size_t i = 0; i < n; i++)
		if (!strcmp(tests[i].name, argv[1])) {
			// Per-function stream, so a subset run repeats the full run's cases.
			state = strtoull(argv[3], 0, 0);
			for (const char *p = argv[1]; *p; p++) state = state * 131 + *p;
			tests[i].run();
			flush();
			return fflush(stdout) ? 1 : 0;
		}
	return 2;
}

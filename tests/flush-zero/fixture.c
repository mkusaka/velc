/* Results and flags of the math functions near zero, first in the usual mode
   and then with subnormal numbers flushed to zero (DAZ and FTZ on x86-64, FZ on
   AArch64). A comparison of the number with zero is then true for a subnormal
   one, where musl looks at its bits. ceil and floor are in floorceil-denormal. */
#define _GNU_SOURCE
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

float scalbf(float, float);

#ifdef __x86_64__
static void begin(int flush)
{
	uint32_t c = flush ? 0x9fc0 : 0x1f80;
	__asm__ volatile("ldmxcsr %0" : : "m"(c));
}
static unsigned end(void)
{
	uint32_t c, usual = 0x1f80;
	__asm__ volatile("stmxcsr %0" : "=m"(c));
	__asm__ volatile("ldmxcsr %0" : : "m"(usual));
	return c & 0x3f;
}
#else
static void begin(int flush)
{
	uint64_t c = flush ? 1 << 24 : 0, none = 0;
	__asm__ volatile("msr fpcr, %0; msr fpsr, %1" : : "r"(c), "r"(none));
}
static unsigned end(void)
{
	uint64_t c, usual = 0;
	__asm__ volatile("mrs %0, fpsr; msr fpcr, %1" : "=&r"(c) : "r"(usual));
	return c & 0x9f;
}
#endif

#define ONE(X) X(acos) X(acosh) X(asin) X(asinh) X(atan) X(atanh) X(cbrt) X(cos) X(cosh) X(erf) X(erfc) \
	X(exp) X(exp10) X(exp2) X(expm1) X(fabs) X(j0) X(j1) X(lgamma) X(log) X(log10) X(log1p) X(log2) \
	X(logb) X(nearbyint) X(rint) X(round) X(significand) X(sin) X(sinh) X(sqrt) X(tan) X(tanh) \
	X(tgamma) X(trunc) X(y0) X(y1)
#define TWO(X) X(atan2) X(copysign) X(drem) X(fdim) X(fmax) X(fmin) X(fmod) X(hypot) X(nextafter) X(pow) \
	X(remainder) X(scalb)
#define ROW(name) {#name, name, name##f},
static const struct {
	const char *name;
	double (*wide)(double);
	float (*narrow)(float);
} one[] = {ONE(ROW)};
static const struct {
	const char *name;
	double (*wide)(double, double);
	float (*narrow)(float, float);
} two[] = {TWO(ROW)};

static uint64_t state = 88172645463325252;
static uint64_t next(void)
{
	state ^= state << 13;
	state ^= state >> 7;
	return state ^= state << 17;
}
/* A subnormal number, a zero, a small one, one near 1, or a subnormal limit. */
static uint64_t pick(int kind, int bits, uint64_t near)
{
	uint64_t v = next(), sign = (v >> 63) << (bits == 52 ? 63 : 31), low = v & ((1ull << bits) - 1), e = v >> 53;
	switch (kind % 5) {
	case 0: return sign | low;
	case 1: return sign;
	case 2: return sign | (1 + (e & 3)) << bits | low;
	case 3: return sign | (near + (e & 15)) << bits | low;
	}
	return sign | (v & 1 ? 1 : (1ull << bits) - 1);
}
static double wide(int kind)
{
	uint64_t u = pick(kind, 52, 0x3f8);
	double x;
	memcpy(&x, &u, 8);
	return x;
}
static float narrow(int kind)
{
	uint32_t u = pick(kind, 23, 0x78);
	float x;
	memcpy(&x, &u, 4);
	return x;
}
static void show(const char *name, int flush, int k, double y, float z, unsigned a, unsigned b)
{
	uint64_t u;
	uint32_t v;
	memcpy(&u, &y, 8);
	memcpy(&v, &z, 4);
	printf("%s %d %d %llx %x %x %x\n", name, flush, k, y != y ? 1ull : (unsigned long long)u, a, z != z ? 1 : v, b);
}

int main(void)
{
	for (int flush = 0; flush < 2; flush++)
		for (int k = 0; k < 400; k++) {
			for (unsigned i = 0; i < sizeof one / sizeof *one; i++) {
				volatile double x = wide(k), y;
				volatile float p = narrow(k), q;
				unsigned a, b;
				begin(flush), y = one[i].wide(x), a = end();
				begin(flush), q = one[i].narrow(p), b = end();
				show(one[i].name, flush, k, y, q, a, b);
			}
			for (unsigned i = 0; i < sizeof two / sizeof *two; i++) {
				volatile double x = wide(k), w = wide(k / 5), y;
				volatile float p = narrow(k), r = narrow(k / 5), q;
				unsigned a, b;
				begin(flush), y = two[i].wide(x, w), a = end();
				begin(flush), q = two[i].narrow(p, r), b = end();
				show(two[i].name, flush, k, y, q, a, b);
			}
		}
	return 0;
}

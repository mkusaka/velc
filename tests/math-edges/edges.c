// Every threshold of the C of musl's src/math and src/complex, with its two
// neighbours and both signs, in every rounding mode, for both architectures.
//
// usage: edges                        names of the functions
//        edges NAME                   one digest for each mode and 256 calls
//        edges NAME MODE BLOCK        the calls of one block, one per line
// A digest covers the bits of the results, the outputs through pointers, the
// exception flags and errno. A NaN is its sign, quiet bit and payload.
#define _GNU_SOURCE
#include <complex.h>
#include <errno.h>
#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef float F;
typedef double D;
typedef long double L;
typedef float _Complex CF;
typedef double _Complex CD;
typedef long double _Complex CL;
typedef unsigned __int128 bits;
F exp10f(F), pow10f(F), dremf(F, F), scalbf(F, F);
D exp10(D), pow10(D), drem(D, D), scalb(D, D);
L exp10l(L), pow10l(L), lgammal_r(L, int *);
int __fpclassify(D), __fpclassifyf(F), __fpclassifyl(L), __signbit(D), __signbitf(F), __signbitl(L);

// The harness sets and reads the environment itself. Modes from 4 on start with
// the inexact flag, which some of the rounding functions look at.
#ifdef __x86_64__
static void begin(int m)
{
	uint16_t cw = 0x37f | (m & 3) << 10; uint32_t mx = 0x1f80 | (m & 3) << 13 | (m & 4) << 3;
	__asm__ volatile("fnclex; fldcw %0; ldmxcsr %1" :: "m"(cw), "m"(mx) : "memory");
}
static uint32_t end(void)
{
	uint16_t sw; uint32_t mx;
	__asm__ volatile("fnstsw %0; stmxcsr %1" : "=m"(sw), "=m"(mx) :: "memory");
	begin(0);
	return (sw | mx) & 63;
}
#define MANT 64
#else
static void begin(int m)
{
	__asm__ volatile("msr fpcr, %0; msr fpsr, %1" :: "r"((uint64_t)(m & 3) << 22), "r"((uint64_t)(m & 4) << 2) : "memory");
}
static uint32_t end(void)
{
	uint64_t s;
	__asm__ volatile("mrs %0, fpsr" : "=r"(s) :: "memory");
	begin(0);
	return s & 0x9f;
}
#define MANT 113
#endif

// Encodings: the next number is the next integer, except across the explicit
// leading bit of binary80, which `stepl` keeps.
static bits bF(F x) { uint32_t b; memcpy(&b, &x, 4); return b; }
static bits bD(D x) { uint64_t b; memcpy(&b, &x, 8); return b; }
static bits bL(L x) { bits b = 0; memcpy(&b, &x, MANT == 64 ? 10 : 16); return b; }
static F vF(uint32_t b) { F x; memcpy(&x, &b, 4); return x; }
static D vD(uint64_t b) { D x; memcpy(&x, &b, 8); return x; }
static L vL(bits b) { L x = 0; memcpy(&x, &b, MANT == 64 ? 10 : 16); return x; }
static F stepF(F x, int d) { uint32_t b = bF(x), s = b & 0x80000000; b ^= s; return vF(d < 0 && !b ? s : s | (b + d)); }
static D stepD(D x, int d) { uint64_t b = bD(x), s = b & 1ull << 63; b ^= s; return vD(d < 0 && !b ? s : s | (b + d)); }
static L stepL(L x, int d)
{
	bits b = bL(x), s = b & (bits)1 << (MANT == 64 ? 79 : 127);
	b ^= s;
	if (d < 0 && !b) return x;
#if MANT == 64
	uint64_t m = (uint64_t)b + d; unsigned e = (unsigned)(b >> 64);
	if (d > 0 && !m) { m = 1ull << 63; e++; }
	if (e && !(m >> 63)) { if (e > 1) m |= 1ull << 63; e--; }
	if (!e && m >> 63) e = 1;
	return vL((bits)e << 64 | m | s);
#else
	return vL(s | (b + d));
#endif
}

#define CAP 60000
static F xF[CAP], pF[600]; static D xD[CAP], pD[600]; static L xL[CAP], pL[600];
static size_t nF, nD, nL, qF, qD, qL;

// High words that the C compares, most of them once per function.
static const uint32_t high[] = {
	0x3c600000, 0x3c700000, 0x3c900000, 0x3ca00000, 0x3e100000, 0x3e300000, 0x3e400000, 0x3e46a09e, 0x3e500000,
	0x3f200000, 0x3fcda661, 0x3fd00000, 0x3fd058ae, 0x3fd62e42, 0x3fda827a, 0x3fdc0000, 0x3fe00000, 0x3fe193ea,
	0x3fe59428, 0x3fe60000, 0x3fe62e42, 0x3fe6a09e, 0x3fe76944, 0x3fe921fb, 0x3feb0000, 0x3feccccc, 0x3fef3333,
	0x3ff00000, 0x3ff0a2b2, 0x3ff30000, 0x3ff3b4c4, 0x3ff40000, 0x3ffbb4c3, 0x40000000, 0x4002d97c, 0x40038000,
	0x4006db6d, 0x400f6a7a, 0x40122e8b, 0x4012d97c, 0x4015fdbc, 0x40180000, 0x401921fb, 0x401c463b, 0x40200000,
	0x40340000, 0x40360000, 0x403c0000, 0x4043687a, 0x40670000, 0x40862e42, 0x4096b8e4, 0x4096bbaa, 0x413921fb,
	0x41dfffff, 0x43900000, 0x44100000, 0x48000000, 0x52d00000, 0x7fe00000, 0x3fd2bec4, 0x3fd2bec3, 0x40700000 };
static const uint32_t word[] = {
	0x21800000, 0x23800000, 0x31800000, 0x32800000, 0x33000000, 0x33800000, 0x35000000, 0x35800000, 0x39000000,
	0x39800000, 0x3a000000, 0x3e800000, 0x3e82c578, 0x3e95f619, 0x3eb17218, 0x3ed413d0, 0x3ee00000, 0x3e6d3308,
	0x3f000000, 0x3f0c9f54, 0x3f300000, 0x3f317217, 0x3f330000, 0x3f3504f3, 0x3f3b4a20, 0x3f490fda, 0x3f580000,
	0x3f666666, 0x3f800000, 0x3f851592, 0x3f980000, 0x3f9da620, 0x3fa00000, 0x3fdda618, 0x40000000, 0x4016cbe3,
	0x401c0000, 0x4036d917, 0x4036db6d, 0x407b53d1, 0x409173eb, 0x40afeddf, 0x40c00000, 0x40e231d5, 0x41000000,
	0x41100000, 0x41200000, 0x41300000, 0x4195b844, 0x41e00000, 0x42b17217, 0x42b17218, 0x43400074, 0x4340b1e7,
	0x4c800000, 0x4dc90fdb, 0x58800000, 0x5c800000, 0x7f000000 };
// The same for long double: the biased exponent and the first 16 bits of the significand.
static const uint32_t upper[] = {
	0x3fbe8000, 0x3fc08000, 0x3ffced33, 0x3ffd8000, 0x3ffd9400, 0x3ffda000, 0x3ffeac9f, 0x3ffebb4a, 0x3ffed800, 0x3ffee666,
	0x3ffeee00, 0x3ffec90f, 0x3fff8000, 0x3fff9da6, 0x3fffa000, 0x3fffc90f, 0x3fffdda6, 0x40008000, 0x4000b6db, 0x4001c90f,
	0x4001d555, 0x40028000, 0x4005d600, 0x401dc90f, 0x40388000, 0x40418000, 0x403c8000, 0x3ffd82c5, 0x3ffe8c9f, 0x400cb172 };
// Decimal thresholds, overflow and underflow limits and the edges of the routes near one.
static const L plain[] = {
	0x1.62e42fefa39efp9L, 0x1.6232bdd7abcd2p9L, 0x1.74910d52d3051p9L, 0x1.74385446d71c3p9L, 0x1.62e42ep6L, 0x1.9fe368p6L,
	0x1.9d1d9ep6L, 0x1.5d589ep6L, 0x1.fffffffd1d571p6L, 88.721679688L, 709.782712893383973096L, 710.475860073943942L,
	11356.5234062941439488L, 11399.4985314888605581L, 11355.137111933024058L, 11514.0L, 11433.4627L, 11357.21655L, 0.67434L, 0.03125L,
	0x1.34413509f79ffp8L, 0x1.434e6420f4374p8L, 0x1.439b746e36b52p8L, 38.531839419103626L, 45.154499349597180L, 4932.0754489586679L,
	4950.9945L, 171.62437695630272L, 170.6243L, 143.01608L, 184.0L, 35.04010009765625L, 36.0L, 1755.455L, 1024.0L, 26.5432L, 27.2264L,
	9.194549560546875L, 10.054L, 106.53L, 0.9375L, 1.0634765625L, 0x1.f0p-1L, 0x1.109p0L, 0x1.f52577p-1L, 0x1.0b5590p0L, 1.46163214496836234126L,
	0.23164L, 0.7316321L, 1.7316321L, 0x1.921fb54442d18469898cc51701b8p0L, 0x1.45f306dc9c882a53f84eafa3ea6ap-1L,
	0x1.6a09e667f3bcc908b2fb1366ea95p0L, 0x1.6a09e667f3bcc908b2fb1366ea95p-1L, 16381.0L, 16382.0L, 16384.0L, 16445.0L, 16446.0L, 16494.0L, 16495.0L,
	65000.0L, 65001.0L, 1022.0L, 1023.0L, 1074.0L, 1075.0L, 1076.0L, 1e9L, 1e4L, 0x1.d4a13p0L, 0x1.8ap6L, 4294967295.5L, 2147483647.5L, 2147483648.5L };

#define ADD(T, X) do { T a_ = (X); if (a_ == a_ && n##T + 6 < CAP) for (int d_ = -1; d_ < 2; d_++) \
	if (!(d_ > 0 && isinf(a_))) { T b_ = step##T(a_, d_); x##T[n##T++] = b_; x##T[n##T++] = -b_; } } while (0)
#define ALL(X) do { L v_ = (X); ADD(F, (F)v_); ADD(D, (D)v_); ADD(L, v_); } while (0)
#define PICK(T, X) do { T a_ = (X); if (a_ == a_) { p##T[q##T++] = a_; p##T[q##T++] = -a_; } } while (0)

static L two(int e)
{
	if (e < -16382) return vL((bits)1 << (e + 16381 + MANT));
	return vL((bits)(e + 16383) << (MANT == 64 ? 64 : 112) | (MANT == 64 ? (bits)1 << 63 : 0));
}
static void points(void)
{
	static const L pio4 = 0x1.921fb54442d18469898cc51701b8p-1L, ln2 = 0x1.62e42fefa39ef35793c7673007e6p-1L;
	for (size_t i = 0; i < sizeof high / 4; i++) {
		uint64_t h = (uint64_t)high[i] << 32;
		ADD(D, vD(h)); ADD(D, vD(h | 0xffffffff)); ADD(D, vD(h | 0x80000000));
		if (i % 4 == 0) PICK(D, vD(h));
	}
	for (size_t i = 0; i < sizeof word / 4; i++) { ADD(F, vF(word[i])); if (i % 4 == 0) PICK(F, vF(word[i])); }
	for (size_t i = 0; i < sizeof upper / 4; i++) {
		L t = (upper[i] & 0xffff) * two((int)(upper[i] >> 16) - 16383 - 15);
		ADD(L, t); ADD(L, t + t / (upper[i] & 0xffff));
		if (i % 3 == 0) PICK(L, t);
	}
	for (size_t i = 0; i < sizeof plain / sizeof *plain; i++) {
		ALL(plain[i]);
		if (i % 5 == 0) { PICK(F, plain[i]); PICK(D, plain[i]); PICK(L, plain[i]); }
	}
	for (int e = -1074; e < 1024; e++) { D x = (D)two(e); ADD(D, x); if (e >= -149 && e < 128) ADD(F, (F)x); }
	for (int e = -16381 - MANT; e < 16384; e++)
		if (e < -16370 || e > 16370 || (e > -170 && e < 170) || e % 113 == 0 || (e > 8185 && e < 8200) || (e < -8185 && e > -8200)) ADD(L, two(e));
	// Rounding, the tables of 2^(i/N) and the first quarter turns.
	for (int i = 0; i <= 1100; i++) ALL(i / 256.0L);
	for (int i = 9; i < 420; i++) ALL(i / 2.0L);
	for (int i = 211; i < 1800; i += 37) ALL(i);
	for (int i = 1; i < 70; i++) ALL(i * pio4);
	for (int e = 6; e < 128; e += 3) ALL(two(e) * pio4);
	for (int i = 0; i < 128; i += 5) { ALL((i + 0.5L) * ln2 / 128); ALL((i * 9 + 0.5L) * ln2 / 32); ALL((i * 11 + 0.5L) * ln2); }
	// The intervals of the logarithms, which start at an offset below one.
	for (int i = 0; i < 128; i++) { ADD(D, vD(0x3fe6000000000000 + ((uint64_t)i << 45))); ADD(D, vD(0x3fe6955500000000 + ((uint64_t)i << 45))); }
	for (int i = 0; i < 32; i++) ADD(F, vF(0x3f330000 + ((uint32_t)i << 18)));
	// The arguments next to a multiple of pi/2, and an odd subnormal.
	// Next to 3pi/2, where musl multiplies a constant by three in the current rounding mode.
	ADD(D, vD(0x4012d979ebef514e)); ADD(D, vD(0x4012d99865d469ac));
	ADD(D, 6381956970095103 * 0x1p797); ADD(F, 16367173 * 0x1p72f); ADD(D, 0x1.234567p-1040); ADD(F, 0x1.2344p-130f);
#if MANT == 64
	ADD(L, 0x1.19f53b995cd9e858p9L); ADD(L, 0x1.602e361c66f707d4p17L); ADD(L, 0x1.25d78aff0b2c7cc8p60L); ADD(L, 0x1.2c6c034bb8a59d9cp300L);
#else
	ADD(L, 0x1.b212f745fc1ba8b211e037f40be0p39L); ADD(L, 0x1.5dd656c762eeca7f55002ccfd9f3p22L); ADD(L, 0x1.502681870fdb24b038fbacc13b70p7L);
	ADD(L, 0x1.8085306f3d116c8ca71f2af406bbp1000L);
#endif
	for (uint64_t i = 1, z = 1; i < 500; i++) {
		z = (z ^ z >> 29) * 0x94d049bb133111eb + i; L v = 1 + (L)z / two(64) + (L)(z * z) / two(128);
		v *= two((int)(z >> 40) % (i % 4 ? 12 : 120) - (i % 4 ? 6 : 60)); ALL(v);
	}
	ADD(L, two(-16400) + two(-16420)); ADD(D, INFINITY); ADD(F, INFINITY); ADD(L, INFINITY);
	static const uint64_t nan[] = { 0x7ff8000000000000, 0x7ff8000000001234, 0x7ff0000000000001, 0x7ff4000000005678 };
	for (int i = 0; i < 4; i++) for (int s = 0; s < 2; s++) {
		D d = vD(nan[i] | (uint64_t)s << 63); F f = vF((uint32_t[]){ 0x7fc00000, 0x7fc01234, 0x7f800001, 0x7fa05678 }[i] | (uint32_t)s << 31);
		xD[nD++] = pD[qD++] = d; xF[nF++] = pF[qF++] = f;
		bits b = (bits)0x7fff << (MANT == 64 ? 64 : 112) | (bits)s << (MANT == 64 ? 79 : 127) | (i >> 1 ? 0x1234 : 0x99);
		if (i < 2) b |= (bits)1 << (MANT == 64 ? 62 : 111);
		if (MANT == 64) b |= (bits)1 << 63;
		xL[nL++] = pL[qL++] = vL(b);
	}
#if MANT == 64
	// Pseudo-denormals, unnormals, pseudo-infinities and pseudo-NaNs.
	static const struct { uint16_t e; uint64_t m; } odd[] = {
		{ 0, 1ull << 63 }, { 0, ~0ull }, { 1, 1 }, { 0x3fff, 1ull << 62 }, { 0x3fff, 0 }, { 0x4005, 0x7fffffffffffffff },
		{ 0x7ffe, 1 }, { 0x7fff, 0 }, { 0x7fff, 1 }, { 0x7fff, 1ull << 62 } };
	for (int i = 0; i < 10; i++) for (int s = 0; s < 2; s++) xL[nL++] = vL((bits)(odd[i].e | s << 15) << 64 | odd[i].m);
#endif
	// Fewer values for pairs.
	static const L few[] = { 0, 0x1p-1L, 0x1.8p-1L, 1, 0x1.8p0L, 2, 3, 4, 5, 8, 10, 17, 33, 100, 127, 128, 149, 150, 1000, 0x1p23L, 0x1p24L, 0x1p31L, 0x1p52L,
		0x1p53L, 0x1p63L, 0x1p64L, 0x1p100L, 0x1p-3L, 0x1p-13L, 0x1p-24L, 0x1p-27L, 0x1p-54L, 0x1p-66L, 0x1.00001p0L, 0x1.921fb54442d18p0L, 0x1.921fb54442d18p1L, 0.1L };
	for (size_t i = 0; i < sizeof few / sizeof *few; i++) { PICK(F, few[i]); PICK(D, few[i]); PICK(L, few[i]); }
	static const int edge[] = { 0, 1, 2, 20, 30, 60, 100 };
	for (int i = 0; i < 7; i++) {
		int e = edge[i]; PICK(F, (F)two(-149 + e)); PICK(F, (F)two(127 - e)); PICK(D, (D)two(-1074 + e * 5)); PICK(D, (D)two(1023 - e * 5));
		PICK(L, two(-16381 - MANT + 1 + e)); PICK(L, two(16383 - e * 30));
	}
	PICK(F, FLT_MIN); PICK(F, FLT_MIN - 0x1p-149f); PICK(F, FLT_MAX); PICK(F, 1 - 0x1p-24f); PICK(F, 1 + 0x1p-23f); PICK(F, 1 - 0x1p-23f); PICK(F, INFINITY); PICK(F, 0x1.fffffep23f); PICK(F, 0x1p23f - 0.5f);
	PICK(D, DBL_MIN); PICK(D, DBL_MIN - 0x1p-1074); PICK(D, DBL_MAX); PICK(D, 1 - 0x1p-53); PICK(D, INFINITY); PICK(D, 0x1p53 - 1); PICK(D, 0x1p52 - 0.5);
	PICK(L, LDBL_MIN); PICK(L, LDBL_MIN - two(-16381 - MANT + 1)); PICK(L, LDBL_MAX); PICK(L, 1 - LDBL_EPSILON / 2); PICK(L, INFINITY); PICK(L, 1 / LDBL_EPSILON - 1);
}

#define BLOCK 256
static int wantmode = -1; static size_t wantblock;
static uint64_t hash; static size_t calls;
static void put(bits v) { for (int i = 0; i < 2; i++) { hash = (hash ^ (uint64_t)v) * 0x9e3779b97f4a7c15u; hash ^= hash >> 29; v >>= 64; } }
static void show(const char *n, bits v) { printf(" %s %llx:%016llx", n, (unsigned long long)(v >> 64), (unsigned long long)v); }
static void record(int m, int in, int out, const bits *v, uint32_t flags, int e)
{
	if (wantmode < 0) for (int i = in; i < in + out; i++) put(v[i]);
	if (wantmode < 0) put(flags | (uint32_t)e << 8);
	else if (wantmode == m && calls / BLOCK == wantblock) {
		for (int i = 0; i < in + out; i++) show(i < in ? "in" : "out", v[i]);
		printf(" flags %02x errno %d\n", flags, e);
	}
	if (++calls % BLOCK == 0 && wantmode < 0) printf("%d %zu %016llx\n", m, calls / BLOCK - 1, (unsigned long long)hash), hash = 0;
}
static void finish(int m)
{
	if (wantmode < 0) printf("%d %zu %016llx\n", m, calls / BLOCK, (unsigned long long)hash);
	hash = calls = 0;
}
#define CALL(m, IN, OUT, STMT, ...) do { errno = 0; begin(m); STMT; uint32_t fl_ = end(); int e_ = errno; \
	bits v_[] = { __VA_ARGS__ }; record(m, IN, OUT, v_, fl_, e_); } while (0)
static int modes = 4;
#define MODES for (int m = 0; m < modes; finish(m), m++) if (wantmode < 0 || wantmode == m)
#define ONE(T) MODES for (size_t i = 0; i < n##T; i++) { volatile T vx = x##T[i]; T x = vx;
#define TWO(T) MODES for (size_t i = 0; i < pairs##T(); i++) { T x, y; pair##T(i, &x, &y);

// All pairs of the short list; then every difference of exponents, with even and odd significands.
#define PAIR(T, LOW, HIGH, HALF) \
static const int base##T[] = { LOW, LOW + 40, -HALF, -1, 0, HALF - 1, HALF, HIGH }; \
static size_t pairs##T(void) { return q##T * q##T + 8 * 150 * 4; } \
static void pair##T(size_t i, T *x, T *y) \
{ \
	if (i < q##T * q##T) { *x = p##T[i / q##T]; *y = p##T[i % q##T]; return; } \
	i -= q##T * q##T; \
	int e = base##T[i / 600], d = e + (int)(i / 4 % 150) - 75; \
	*x = e < LOW ? 0 : (T)two(e); *y = d < LOW || d > HIGH ? 1 : (T)two(d); \
	if (i & 1) *x = step##T(*x, 1); \
	if (i & 2) *y = step##T(*y, d % 2 ? -1 : 1); \
	if (i % 7 == 3) *x = -*x; \
	if (i % 5 == 3) *y = -*y; \
}
PAIR(F, -149, 127, 62)
PAIR(D, -1074, 1023, 511)
PAIR(L, -16494, 16383, 8191)

#define U(T, n) static void t_##n(void) { ONE(T) T r; CALL(m, 1, 1, r = n(x), b##T(x), b##T(r)); } }
#define N(T, n) static void t_##n(void) { ONE(T) long long r; CALL(m, 1, 1, r = n(x), b##T(x), (uint64_t)r); } }
#define B(T, n) static void t_##n(void) { TWO(T) T r; CALL(m, 2, 1, r = n(x, y), b##T(x), b##T(y), b##T(r)); } }
#define Z(T, n) static void t_##n(void) { TWO(T) C##T z, r; __real__ z = x; __imag__ z = y; CALL(m, 2, 2, r = n(z), b##T(x), b##T(y), b##T(__real__ r), b##T(__imag__ r)); } }
#define ZR(T, n) static void t_##n(void) { TWO(T) C##T z; T r; __real__ z = x; __imag__ z = y; CALL(m, 2, 1, r = (n)(z), b##T(x), b##T(y), b##T(r)); } }
static const int counts[] = { 0, 1, -1, 2, -2, 23, -24, 52, -53, 126, -126, 127, -127, 128, -149, 254, -252, 255, 381, -382, 1022, -1022, 1023, -1023, 1024,
	-1074, 2046, -1991, 2047, 3069, -3067, 16382, -16382, 16383, 16384, -16494, 32766, 49149, -49146, 65000, INT32_MAX, INT32_MIN };
#define K(T, n, I) static void t_##n(void) { MODES for (size_t i = 0; i < q##T * 42; i++) { T x = p##T[i / 42], r; I k = counts[i % 42]; if (sizeof k == 8 && i % 11 == 1) k *= 0x100000001; \
	CALL(m, 2, 1, r = n(x, k), b##T(x), (uint64_t)k, b##T(r)); } }
static const int orders[] = { 0, 1, -1, 2, -2, 3, 4, 7, -3, 33, 34, -6, 100 };
#define J(T, fn) static void t_##fn(void) { MODES for (size_t i = 0; i < n##T * 13; i += 7) { T x = x##T[i / 13], r; int k = orders[i % 13]; \
	CALL(m, 2, 1, r = fn(k, x), (uint64_t)k, b##T(x), b##T(r)); } }
#define E(T, n) static void t_##n(void) { ONE(T) T r; int e = 77; CALL(m, 1, 2, r = n(x, &e), b##T(x), b##T(r), (uint32_t)e); } }
#define M(T, n) static void t_##n(void) { ONE(T) T r, p = 77; CALL(m, 1, 2, r = n(x, &p), b##T(x), b##T(r), b##T(p)); } }
#define SC(T, n) static void t_##n(void) { ONE(T) T s = 7, c = 7; CALL(m, 1, 2, n(x, &s, &c), b##T(x), b##T(s), b##T(c)); } }
#define G(T, n) static void t_##n(void) { ONE(T) T r; signgam = 7; CALL(m, 1, 2, r = n(x), b##T(x), b##T(r), (uint32_t)signgam); } }
#define Q(T, n) static void t_##n(void) { TWO(T) T r; int q = 77; CALL(m, 2, 2, r = n(x, y, &q), b##T(x), b##T(y), b##T(r), (uint32_t)q); } }
// The last z makes the product half a unit of the sum, or next to it.
#define A(T, n) static void t_##n(void) { MODES for (size_t i = 0; i < q##T * q##T; i++) for (int k = 0; k < 7; k++) { T x = p##T[i / q##T], y = p##T[i % q##T], z, r; \
	z = k < 2 ? step##T(-(x * y), k) : k == 2 ? x * y : k == 6 ? x * y * (T)two(sizeof(T) == 4 ? 24 : sizeof(T) == 8 ? 53 : MANT) : p##T[(i * 7 + k) % q##T]; CALL(m, 3, 1, r = n(x, y, z), b##T(x), b##T(y), b##T(z), b##T(r)); } }
#define W(T, n) static void t_##n(void) { MODES for (size_t i = 0; i < q##T * q##T * 5; i++) { L y = pL[i % qL]; T x = p##T[i / 5 % q##T], r; if (i % 3 == 0) y = x; \
	if (i % 3 == 1) y = stepL(x, i % 2 ? 1 : -1); CALL(m, 2, 1, r = n(x, y), b##T(x), bL(y), b##T(r)); } }
#define P(T, n) static void t_##n(void) { MODES for (size_t i = 0; i < 40000; i++) { C##T z, w, r; T v[4]; size_t h = i * 2654435761u >> 3; \
	for (int k = 0; k < 4; k++) v[k] = p##T[(h >> k * 7) % q##T]; if (i % 2) for (int k = 0; k < 4; k++) v[k] = xF[(h >> k) % nF]; \
	__real__ z = v[0]; __imag__ z = v[1]; __real__ w = v[2]; __imag__ w = v[3]; \
	CALL(m, 4, 2, r = n(z, w), b##T(v[0]), b##T(v[1]), b##T(v[2]), b##T(v[3]), b##T(__real__ r), b##T(__imag__ r)); } }

#define THREE(X, K, n) X(K, D, n) X(K, F, n##f) X(K, L, n##l)
#define LIST(X) \
	THREE(X, U, acos) THREE(X, U, acosh) THREE(X, U, asin) THREE(X, U, asinh) THREE(X, U, atan) THREE(X, U, atanh) THREE(X, U, cbrt) \
	THREE(X, U, ceil) THREE(X, U, cos) THREE(X, U, cosh) THREE(X, U, erf) THREE(X, U, erfc) THREE(X, U, exp) THREE(X, U, exp10) THREE(X, U, exp2) \
	THREE(X, U, expm1) THREE(X, U, fabs) THREE(X, U, floor) X(U, D, j0) X(U, F, j0f) X(U, D, j1) X(U, F, j1f) THREE(X, U, log) THREE(X, U, log10) \
	THREE(X, U, log1p) THREE(X, U, log2) THREE(X, U, logb) THREE(X, U, nearbyint) THREE(X, U, pow10) THREE(X, U, rint) THREE(X, U, round) \
	X(U, D, significand) X(U, F, significandf) THREE(X, U, sin) THREE(X, U, sinh) THREE(X, U, sqrt) THREE(X, U, tan) THREE(X, U, tanh) \
	THREE(X, U, tgamma) THREE(X, U, trunc) X(U, D, y0) X(U, F, y0f) X(U, D, y1) X(U, F, y1f) \
	THREE(X, N, lrint) THREE(X, N, llrint) THREE(X, N, lround) THREE(X, N, llround) THREE(X, N, ilogb) X(N, D, finite) X(N, F, finitef) \
	THREE(X, N, __fpclassify) THREE(X, N, __signbit) THREE(X, B, atan2) THREE(X, B, copysign) X(B, D, drem) X(B, F, dremf) THREE(X, B, fdim) \
	THREE(X, B, fmax) THREE(X, B, fmin) THREE(X, B, fmod) THREE(X, B, hypot) THREE(X, B, nextafter) THREE(X, B, pow) THREE(X, B, remainder) \
	X(B, D, scalb) X(B, F, scalbf) THREE(X, W, nexttoward) X(KI, D, scalbn) X(KI, F, scalbnf) X(KI, L, scalbnl) X(KI, D, ldexp) X(KI, F, ldexpf) X(KI, L, ldexpl) \
	X(KL, D, scalbln) X(KL, F, scalblnf) X(KL, L, scalblnl) X(J, D, jn) X(J, F, jnf) X(J, D, yn) X(J, F, ynf) THREE(X, E, frexp) \
	X(E, D, lgamma_r) X(E, F, lgammaf_r) X(E, L, lgammal_r) THREE(X, M, modf) THREE(X, SC, sincos) THREE(X, G, lgamma) THREE(X, Q, remquo) THREE(X, A, fma) \
	THREE(X, Z, cacos) THREE(X, Z, cacosh) THREE(X, Z, casin) THREE(X, Z, casinh) THREE(X, Z, catan) THREE(X, Z, catanh) THREE(X, Z, ccos) THREE(X, Z, ccosh) \
	THREE(X, Z, cexp) THREE(X, Z, clog) THREE(X, Z, conj) THREE(X, Z, cproj) THREE(X, Z, csin) THREE(X, Z, csinh) THREE(X, Z, csqrt) THREE(X, Z, ctan) THREE(X, Z, ctanh) \
	THREE(X, ZR, cabs) THREE(X, ZR, carg) THREE(X, ZR, creal) THREE(X, ZR, cimag) THREE(X, P, cpow)
#define KI(T, n) K(T, n, int)
#define KL(T, n) K(T, n, long)
#define DEFINE(k, T, n) k(T, n)
#define ENTRY(k, T, n) { #n, t_##n },
LIST(DEFINE)
static const struct { const char *name; void (*run)(void); } tests[] = { LIST(ENTRY) };

int main(int argc, char **argv)
{
	size_t n = sizeof tests / sizeof *tests;
	// velc rounds fmal correctly on AArch64, which musl does not (docs/aarch64.md).
	if (argc == 1) { for (size_t i = 0; i < n; i++) if (MANT == 64 || strcmp(tests[i].name, "fmal")) puts(tests[i].name); return 0; }
	if (argc == 4) wantmode = atoi(argv[2]), wantblock = strtoul(argv[3], 0, 10);
	points();
	// The reduction of a large unnormal gives a sine of 2^353 in musl. velc gives
	// a NaN and invalid, as x87 does for such an operand (tests/math-trig80/README.md).
	if (MANT == 64 && strstr("sinl cosl tanl sincosl", argv[1]))
		for (size_t i = 0; i < nL; i++) if ((bL(xL[i]) & ~((bits)1 << 79)) == ((bits)0x7ffe << 64 | 1)) xL[i] = 1;
	if (strstr(argv[1], "rint") || strstr(argv[1], "nearby") || !strcmp(argv[1], "fmaf")) modes = 8;
	for (size_t i = 0; i < n; i++) if (!strcmp(tests[i].name, argv[1])) { tests[i].run(); return ferror(stdout) || fflush(stdout); }
	return 2;
}

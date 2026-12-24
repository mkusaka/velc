/* The arithmetic core against the compiler's binary128 support library. */
#include "samples.h"
#pragma STDC FENV_ACCESS ON
#define L long double
L velc_add(L, L), velc_sub(L, L), velc_mul(L, L), velc_div(L, L), velc_sqrt(L);
int velc_eq(L, L), velc_lt(L, L), velc_le(L, L), velc_gt(L, L), velc_ge(L, L), velc_to_i32(L);
L velc_from_i64(int64_t), velc_from_u64(uint64_t), velc_from_f64(double), velc_from_f32(float);
double velc_to_f64(L);
float velc_to_f32(L);
int64_t velc_to_i64(L);

enum { ADD, SUB, MUL, DIV, SQRT, EQ, LT, LE, GT, GE, TOF64, TOF32, TOI64, TOI32, I64, U64, F64, F32, N };
static const char *const names[N] = {"add", "sub", "mul", "div", "sqrt", "eq", "lt", "le", "gt", "ge",
	"to_f64", "to_f32", "to_i64", "to_i32", "from_i64", "from_u64", "from_f64", "from_f32"};
static long same[N], differ[N];

#define CHECK(op, type, theirs, ours) do { \
	volatile type t_, o_; u128 a_ = 0, b_ = 0; \
	fesetround(modes[mode]); feclearexcept(FE_ALL_EXCEPT); \
	t_ = (theirs); int f_ = fetestexcept(FE_ALL_EXCEPT); feclearexcept(FE_ALL_EXCEPT); \
	o_ = (ours); int g_ = fetestexcept(FE_ALL_EXCEPT); fesetround(FE_TONEAREST); \
	memcpy(&a_, (void *)&t_, sizeof t_); memcpy(&b_, (void *)&o_, sizeof o_); \
	if (a_ == b_ && f_ == g_) same[op]++; \
	else if (differ[op]++ < 3) printf("%s mode %d x %016lx%016lx y %016lx%016lx lib %016lx%016lx/%x " \
		"velc %016lx%016lx/%x\n", names[op], mode, (long)(bits(x) >> 64), (long)bits(x), \
		(long)(bits(y) >> 64), (long)bits(y), (long)(a_ >> 64), (long)a_, f_, (long)(b_ >> 64), (long)b_, g_); \
	} while (0)

static void pair(u128 a, u128 b)
{
	volatile L x = value(a), y = value(b);
	for (mode = 0; mode < 4; mode++) {
		CHECK(ADD, L, x + y, velc_add(x, y));
		CHECK(SUB, L, x - y, velc_sub(x, y));
		CHECK(MUL, L, x * y, velc_mul(x, y));
		CHECK(DIV, L, x / y, velc_div(x, y));
		CHECK(EQ, int, x == y, velc_eq(x, y));
		CHECK(LT, int, x < y, velc_lt(x, y));
		CHECK(LE, int, x <= y, velc_le(x, y));
		CHECK(GT, int, x > y, velc_gt(x, y));
		CHECK(GE, int, x >= y, velc_ge(x, y));
	}
}
static void one(u128 a, uint64_t raw)
{
	volatile L x = value(a), y = 0;
	volatile double d;
	volatile float f;
	uint32_t low = raw;
	memcpy((void *)&d, &raw, 8);
	memcpy((void *)&f, &low, 4);
	for (mode = 0; mode < 4; mode++) {
		if (!isnan(x))
			CHECK(SQRT, L, sqrtl(x), velc_sqrt(x));
		CHECK(TOF64, double, (double)x, velc_to_f64(x));
		CHECK(TOF32, float, (float)x, velc_to_f32(x));
		CHECK(TOI64, int64_t, (int64_t)x, velc_to_i64(x));
		CHECK(TOI32, int, (int)x, velc_to_i32(x));
		CHECK(I64, L, (L)(int64_t)raw, velc_from_i64(raw));
		CHECK(U64, L, (L)raw, velc_from_u64(raw));
		CHECK(F64, L, (L)d, velc_from_f64(d));
		CHECK(F32, L, (L)f, velc_from_f32(f));
	}
}
/* Finite operands that land near the narrow formats' range limits. */
static u128 narrow_edge(void)
{
	static const int e[] = {0x3fff, 0x3fff + 31, 0x3fff + 63, 0x3fff + 127, 0x3fff - 126, 0x3fff - 149,
		0x3fff + 1023, 0x3fff - 1022, 0x3fff - 1074, 0x3fff + 24, 0x3fff + 53};
	return (sample(0) & ~((u128)0x7fff << 112)) | (u128)(e[next() % 11] - 3 + next() % 6) << 112;
}
int main(int argc, char **argv)
{
	int count = argc > 1 ? atoi(argv[1]) : 1000000;
	u128 signaling = HI(0x7fff000000000000) | 7;
	static const uint64_t raws[] = {0, 1, 1ull << 63, ~0ull, ~0ull >> 1, 0x7ff0000000000001, 0xfff8000000000000,
		0x7ff0000000000000, 0x8000000000000001, 0x7f800001, 0x7fc00000, 0x7f800000, 0x80000001, 0x007fffff,
		0x000fffffffffffff};
	for (size_t i = 0; i <= SPECIALS; i++) {
		u128 a = i < SPECIALS ? special(i) : signaling;
		for (size_t j = 0; j < SPECIALS; j++)
			pair(a, special(j)), pair(special(j), a);
		pair(a, signaling);
		for (size_t j = 0; j < sizeof raws / sizeof *raws; j++)
			one(a, raws[j]);
	}
	for (int i = 0; i < count; i++) {
		u128 a = sample(i % 4), b = sample(i / 4 % 4);
		if (i % 5 == 0) /* cancellation and neighbouring exponents */
			b = a ^ (u128)1 << 127 ^ (u128)next() >> next() % 64 ^ (u128)(next() % 4) << 112;
		pair(a, b);
		one(i % 3 ? narrow_edge() : a, next() >> (i % 2 ? next() % 64 : 0));
	}
	long bad = 0;
	for (int i = 0; i < N; i++) {
		printf("%-9s match %ld different %ld\n", names[i], same[i], differ[i]);
		bad += differ[i];
	}
	return bad != 0;
}

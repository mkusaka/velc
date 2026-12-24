/* The long double functions of <math.h> and <complex.h>. */
#define _GNU_SOURCE
#include "samples.h"
#include <complex.h>
#define L long double
#define C long double _Complex
extern L pow10l(L);
#undef signbit
int __signbitl(L), __fpclassifyl(L);

typedef L (*unary)(L);
typedef L (*binary)(L, L);
typedef long (*integral)(L);
typedef C (*complex1)(C);
typedef L (*real)(C);
#define F(f) {#f, f}
static const struct { const char *n; unary f; } unaries[] = {
	F(sqrtl), F(fabsl), F(ceill), F(floorl), F(truncl), F(rintl), F(nearbyintl), F(roundl), F(logbl),
	F(cbrtl), F(expl), F(exp2l), F(exp10l), F(pow10l), F(expm1l), F(logl), F(log2l), F(log10l), F(log1pl),
	F(sinl), F(cosl), F(tanl), F(asinl), F(acosl), F(atanl), F(sinhl), F(coshl), F(tanhl), F(asinhl),
	F(acoshl), F(atanhl), F(erfl), F(erfcl), F(tgammal),
};
static const struct { const char *n; binary f; } binaries[] = {
	F(copysignl), F(fmodl), F(remainderl), F(fmaxl), F(fminl), F(fdiml), F(nextafterl), F(nexttowardl),
	F(hypotl), F(powl), F(atan2l),
};
static const struct { const char *n; complex1 f; } complexes[] = {
	F(cacosl), F(cacoshl), F(casinl), F(casinhl), F(catanl), F(catanhl), F(ccosl), F(ccoshl), F(cexpl),
	F(clogl), F(conjl), F(cprojl), F(csinl), F(csinhl), F(csqrtl), F(ctanl), F(ctanhl),
};
static const struct { const char *n; real f; } reals[] = {F(cabsl), F(cargl), {"creall", (creall)}, {"cimagl", (cimagl)}};
#define COUNT(a) (sizeof a / sizeof *a)

static struct record r;
static void start(L x, L y, L z)
{
	r = (struct record){.in = {bits(x), bits(y), bits(z)}};
	begin();
}
#define RUN(name, x, y, z, body) do { volatile L X = x, Y = y, Z = z; (void)Y; (void)Z; \
	start(X, Y, Z); body; finish(&r, name); } while (0)

static void one(L x)
{
	for (size_t i = 0; i < COUNT(unaries); i++)
		RUN(unaries[i].n, x, 0, 0, r.out[0] = bits(unaries[i].f(X)));
	RUN("lrintl", x, 0, 0, r.extra = lrintl(X));
	RUN("llrintl", x, 0, 0, r.extra = llrintl(X));
	RUN("lroundl", x, 0, 0, r.extra = lroundl(X));
	RUN("llroundl", x, 0, 0, r.extra = llroundl(X));
	RUN("ilogbl", x, 0, 0, r.extra = ilogbl(X));
	RUN("fpclassifyl", x, 0, 0, r.extra = __fpclassifyl(X));
	RUN("signbitl", x, 0, 0, r.extra = !!__signbitl(X));
	RUN("lgammal", x, 0, 0, signgam = 9; r.out[0] = bits(lgammal(X)); r.extra = signgam);
	int e = 77;
	RUN("lgammal_r", x, 0, 0, r.out[0] = bits(lgammal_r(X, &e)); r.extra = e);
	e = 77;
	RUN("frexpl", x, 0, 0, r.out[0] = bits(frexpl(X, &e)); r.extra = e);
	L a = 0, b = 0;
	RUN("modfl", x, 0, 0, r.out[0] = bits(modfl(X, &a)); r.out[1] = bits(a));
	RUN("sincosl", x, 0, 0, sincosl(X, &a, &b); r.out[0] = bits(a); r.out[1] = bits(b));
	static const long ns[] = {0, 1, -1, 112, -113, 16383, -16382, 16384, -16495, 32766, -33000, 40000, -50000,
		2147483647, -2147483647 - 1, 1l << 40, -(1l << 40)};
	static unsigned turn;
	long n = turn++ % 2 ? ns[turn / 2 % COUNT(ns)] : (long)(turn * 7919u % 33000) - 16500;
	RUN("scalbnl", x, n, 0, r.out[0] = bits(scalbnl(X, n)));
	RUN("ldexpl", x, n, 0, r.out[0] = bits(ldexpl(X, n)));
	RUN("scalblnl", x, n, 0, r.out[0] = bits(scalblnl(X, n)));
}
static void two(L x, L y)
{
	for (size_t i = 0; i < COUNT(binaries); i++)
		RUN(binaries[i].n, x, y, 0, r.out[0] = bits(binaries[i].f(X, Y)));
	int q = 77;
	RUN("remquol", x, y, 0, r.out[0] = bits(remquol(X, Y, &q)); r.extra = q);
	fesetround(FE_TONEAREST);
	volatile double d = x;
	volatile float f = x;
	RUN("nexttoward", d, y, 0, double t = nexttoward(d, Y); memcpy(r.out, &t, 8));
	RUN("nexttowardf", f, y, 0, float t = nexttowardf(f, Y); memcpy(r.out, &t, 4));
	C z = CMPLXL(x, y);
	for (size_t i = 0; i < COUNT(complexes); i++)
		RUN(complexes[i].n, x, y, 0, C t = complexes[i].f(z); memcpy(r.out, &t, 32));
	for (size_t i = 0; i < COUNT(reals); i++)
		RUN(reals[i].n, x, y, 0, r.out[0] = bits(reals[i].f(z)));
}
static void three(L x, L y, L z, L w)
{
	RUN("fmal", x, y, z, r.out[0] = bits(fmal(X, Y, Z)));
	C a = CMPLXL(x, y), b = CMPLXL(z, w);
	RUN("cpowl", x, y, z, C t = cpowl(a, b); memcpy(r.out, &t, 32));
}
/* Arguments of the elementary functions near their interesting points. */
static L interesting(void)
{
	static const L points[] = {0.4375L, 0.6875L, 1.1875L, 2.4375L, 0.5L, 1, -1, 0.67434L, 0x1.921fb54442d18469898cc51701b8p-1L,
		0x1.921fb54442d18469898cc51701b8p0L, 0x1.921fb54442d18469898cc51701b8p+44L, 16384, -16382, -16445, -16494,
		709.78L, -745.13L, 1024, -1074, 308.25L, 15, 16, -15, 2.5L, 1e15L, 170.6L, 0x1p62L, 0x1p63L, 0x1p112L};
	L p = points[next() % COUNT(points)];
	switch (next() % 4) {
	case 0: return p + (L)(int64_t)next() * 0x1p-120L * p;
	case 1: return p + (L)(int64_t)next() * 0x1p-75L;
	case 2: return (L)(int64_t)next() * 0x1p-59L * p;
	default: return (L)((int)(next() % 65536) - 32768) * 0.5L;
	}
}
static L draw(int i)
{
	switch (i % 8) {
	case 0: return value(sample(0));
	case 1: return value(sample(1));
	case 2: case 3: return value(sample(2));
	case 4: return value(sample(3));
	default: return interesting();
	}
}
int main(int argc, char **argv)
{
	int count = argc > 2 ? atoi(argv[2]) : 3000;
	stream = fopen(argv[1], "wb");
	if (!stream)
		return 2;
	setvbuf(stream, 0, _IOFBF, 1 << 20);
	for (mode = 0; mode < 4; mode++) {
		RUN("nanl", 0, 0, 0, r.out[0] = bits(nanl("")); r.out[1] = bits(nanl("0x12")));
		for (size_t i = 0; i < SPECIALS; i++)
			one(value(special(i)));
		for (size_t i = 0; i < SPECIALS; i++)
			for (size_t j = i % 5; j < SPECIALS; j += 5)
				two(value(special(i)), value(special(j)));
		for (size_t i = 0; i < 4000; i++)
			three(value(special(next() % SPECIALS)), value(special(next() % SPECIALS)),
				value(special(next() % SPECIALS)), value(special(next() % SPECIALS)));
		for (int i = 0; i < count; i++) {
			L x = draw(i), y = draw(i / 8), z = draw(i / 64);
			one(x);
			two(x, y);
			if (i % 3 == 0) /* nearly cancelling sums */
				z = -x * y * (1 + (L)(int)(next() % 9 - 4) * 0x1p-112L);
			three(x, y, z, draw(i / 8));
		}
	}
	return fclose(stream) != 0;
}

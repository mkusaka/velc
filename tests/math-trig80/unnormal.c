// An operand without its integer bit is no number for x87. sinl, cosl, tanl and
// sincosl of a large one give a NaN and raise invalid, in every rounding mode.
#define _GNU_SOURCE
#include <fenv.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>

// Not inlined: a call leaves no value of the caller in an x87 register.
__attribute__((noinline)) static int registers(void)
{
	unsigned short status;
	__asm__ volatile("fnstsw %0" : "=m"(status));
	return status >> 11 & 7;
}

static int check(int count, long double a, long double b)
{
	int used = registers();
	int raised = fetestexcept(FE_INVALID);
	feclearexcept(FE_ALL_EXCEPT);
	return a != a && (count == 1 || b != b) && raised && !used;
}

int main(void)
{
	static const uint64_t parts[] = { 0, 1, 1ull << 39, 1ull << 40, 1ull << 62, (1ull << 62) + 1,
		0x123456789abcdef, 0x5555555555555555, ~0ull >> 1 };
	static const int modes[] = { FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO };
	long calls = 0;
	for (int r = 0; r < 4; r++) for (int e = 0x4019; e < 0x7fff; e++)
	for (size_t i = 0; i < sizeof parts / sizeof *parts; i++) for (int s = 0; s < 2; s++) {
		volatile union { long double f; struct { uint64_t part; uint16_t top; } i; } x = { 0 };
		x.i.part = parts[i], x.i.top = e | s << 15;
		long double p = 0, q = 0;
		fesetround(modes[r]);
		feclearexcept(FE_ALL_EXCEPT);
		p = sinl(x.f); int ok = check(1, p, 0);
		p = cosl(x.f); ok &= check(1, p, 0);
		p = tanl(x.f); ok &= check(1, p, 0);
		p = q = 0; sincosl(x.f, &p, &q); ok &= check(2, p, q);
		calls += 4;
		if (!ok) { printf("FAIL mode %d operand %04x:%016llx\n", r, x.i.top, (unsigned long long)x.i.part); return 1; }
	}
	printf("PASS trig80 unnormal operands: %ld calls give a NaN and invalid\n", calls);
	return 0;
}

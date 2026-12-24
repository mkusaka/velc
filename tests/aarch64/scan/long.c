/* Long double items with more digits than a scanner can keep as text: random
   digits, values written out in full, and exponents at the limits.
   Usage: long CASES [SEED]. Prints a digest per block and the counts of errno. */
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint64_t state = 0x9e3779b97f4a7c15;
static uint64_t next(void)
{
	state ^= state << 13;
	state ^= state >> 7;
	state ^= state << 17;
	return state;
}
static unsigned below(unsigned n) { return (next() >> 20) % n; }
static char text[60000];
static uint64_t hash = 14695981039346656037u;
static void add(const void *p, size_t n)
{
	for (const unsigned char *s = p; n; n--) hash = (hash ^ *s++) * 1099511628211u;
}
static char *digits(char *p, unsigned n, int kind)
{
	for (; n; n--) *p++ = kind == 0 ? '0' + below(10) : kind == 1 ? '0' : kind == 2 ? '9' : "05"[below(2)];
	return p;
}
int main(int argc, char **argv)
{
	static const int modes[] = { FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO };
	if (argc > 2) state ^= strtoull(argv[2], 0, 10) << 32;
	unsigned long cases = argc > 1 ? strtoul(argv[1], 0, 10) : 1000, range = 0, odd = 0;
	for (unsigned long i = 0; i < cases; i++) {
		char *p = text;
		if (below(2)) *p++ = "+-"[below(2)];
		if (!below(4)) p = digits(p, below(30), 1);
		if (below(3)) {
			/* A value written out in full, and a little more or less. */
			union { long double f; struct { uint64_t m; uint16_t se; } x; uint64_t w[2]; } v;
			v.f = 0;
			v.w[0] = next();
			v.w[1] = next();
#if LDBL_MANT_DIG == 64
			v.x.m |= 1ull << 63;
			v.x.se = below(3) ? 16383 - below(16383) : 16383 + below(300);
#else
			v.w[1] = (v.w[1] & 0xffffffffffff) | (uint64_t)(below(3) ? 16383 - below(16383) : 16383 + below(300)) << 48;
#endif
			fesetround(FE_TONEAREST);
			int places = below(2) ? 16500 : 11000 + below(5600);
			p += snprintf(p, 40000, "%.*Lf", places, v.f);
			switch (below(4)) {
			case 0: *p++ = '1'; break;
			case 1: p[-1] = p[-1] == '0' ? '1' : p[-1] - 1; break;
			case 2: p = digits(p, below(3000), 1); *p++ = '0' + below(2); break;
			}
		} else {
			*p++ = '1' + below(9);
			unsigned n = 780 + below(below(4) ? 60 : 20000), dot = below(3) ? below(n + 1) : n + 1;
			int kind = below(4);
			for (unsigned k = 0; k < n; k++) {
				if (k == dot) *p++ = '.';
				p = digits(p, 1, k < 40 ? 0 : kind);
			}
			if (!below(3)) *p++ = '0' + below(10);
		}
		if (below(3)) {
			int e = below(5) ? (int)below(40000) - 25000 : (int)below(200) - 5000 - (int)(p - text);
			p += sprintf(p, "%c%d", "eE"[below(2)], e);
		}
		if (!below(20)) p += sprintf(p, "%s", (const char *[]){ "e", "e+", "x", "." }[below(4)]);
		*p = 0;
		int mode = modes[below(4)], used = -1, width = below(4) ? 0 : 1 + below(20000);
		char format[32];
		if (width) sprintf(format, "%%%dLf%%n", width);
		else strcpy(format, "%Lf%n");
		union { long double f; unsigned char b[sizeof(long double)]; } r;
		memset(&r, 0, sizeof r);
		FILE *f = below(2) ? fmemopen(text, p - text, "r") : 0;
		fesetround(mode);
		feclearexcept(FE_ALL_EXCEPT);
		errno = 0;
		int got = f ? fscanf(f, format, &r.f, &used) : sscanf(text, format, &r.f, &used);
		int e = errno, x = fetestexcept(FE_ALL_EXCEPT), rest = f ? fgetc(f) : 0;
		fesetround(FE_TONEAREST);
		if (f) fclose(f);
		range += e == ERANGE;
		odd += got != 1;
		int all[] = { got, used, e, x, rest };
		add(all, sizeof all);
		add(r.b, LDBL_MANT_DIG == 64 ? 10 : 16);
		if (getenv("EACH") || i % 100 == 99) printf("%lu %016llx\n", i, (unsigned long long)hash);
	}
	printf("%lu out of range, %lu without a value\n", range, odd);
	return 0;
}

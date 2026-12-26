/* %a and %A of double and long double: every precision, rounding mode and
   flag, and very long results. A record is a hash. */
#include "gaps.h"
#include <fenv.h>
#include <math.h>
#include <wchar.h>

static uint64_t h = 14695981039346656037u, seed = 1;
static void add(const void *p, size_t n)
{
	for (size_t i = 0; i < n; i++) h = (h ^ ((const unsigned char *)p)[i]) * 1099511628211u;
}
static uint64_t rnd(void)
{
	seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
	return seed * 0x2545f4914f6cdd1d >> 8;
}
static ssize_t sink(void *c, const char *s, size_t n)
{
	(void)c;
	add(&n, sizeof n);
	add(s, n);
	return n;
}
static long double pick(int quad)
{
	union { long double f; struct { uint64_t lo, hi; } i; } q;
	union { double f; uint64_t i; } d;
	uint64_t few = rnd() % 3 ? -1 : ~0ull << (rnd() % 60);
	if (quad) {
		q.i.lo = rnd() % 4 ? rnd() * 257 & few : 0;
		q.i.hi = (rnd() * 257 & 0xffffffffffff & (rnd() % 3 ? -1 : ~0ull << rnd() % 48)) | (rnd() % 8 ? 0x3ff0 + rnd() % 32 : rnd() % 8 ? rnd() & 0x7fff : 0) << 48 | rnd() << 63;
		if (rnd() % 50 == 0) q.f = (long double[]){0, -0.0L, INFINITY, -INFINITY, NAN, 1, 2, 15.5}[rnd() % 8];
		return q.f;
	}
	d.i = (rnd() * 257 & few & 0xfffffffffffff) | (rnd() % 8 ? 0x3f8 + rnd() % 16 : rnd() % 8 ? rnd() & 0x7ff : 0) << 52 | rnd() << 63;
	if (rnd() % 50 == 0) d.f = (double[]){0, -0.0, INFINITY, -INFINITY, NAN, 1, 2, 15.5}[rnd() % 8];
	return d.f;
}

int main(void)
{
	static const int modes[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};
	static char out[70000];
	static wchar_t wide[400];
	setvbuf(stdout, 0, _IOLBF, 0);
	for (int kind = 0; kind < 4; kind++) for (int block = 0; block < 40; block++) {
		for (int k = 0; k < 2500; k++) {
			char f[40], *p = f;
			wchar_t wf[40];
			int quad = kind & 1, r;
			*p++ = '%';
			for (int i = 0; i < 5; i++) if (rnd() % 4 == 0) *p++ = "#+ 0-"[i];
			if (rnd() % 2) p += sprintf(p, "%d", (int)(rnd() % 60));
			if (rnd() % 8) p += sprintf(p, ".%d", (int)(rnd() % 32));
			if (quad) *p++ = 'L';
			*p++ = rnd() % 2 ? 'a' : 'A';
			*p = 0;
			for (int i = 0; i <= p - f; i++) wf[i] = f[i];
			long double x = pick(quad);
			double d = x;
			if (kind < 2) {
				fesetround(modes[rnd() % 4]);
				feclearexcept(FE_ALL_EXCEPT);
				r = quad ? snprintf(out, 300, f, x) : snprintf(out, 300, f, d);
				int e = fetestexcept(FE_ALL_EXCEPT);
				fesetround(FE_TONEAREST);
				add(&e, sizeof e);
				add(out, r + 1);
			} else if (k % 8 == 0) {
				static char buffer[64];
				FILE *s = fopencookie(0, "w", (cookie_io_functions_t){.write = sink});
				setvbuf(s, buffer, rnd() % 4 ? _IOFBF : _IONBF, 9 + rnd() % 50);
				r = quad ? fprintf(s, f, x) : fprintf(s, f, d);
				fclose(s);
			} else {
				r = quad ? swprintf(wide, 400, wf, x) : swprintf(wide, 400, wf, d);
				if (r > 0) add(wide, r * 4);
			}
			add(&r, sizeof r);
		}
		printf("%d %d %016llx\n", kind, block, (unsigned long long)h);
	}
	static const int places[] = {27, 28, 29, 1000, 1099, 1100, 1101, 2000, 5000, 16383, 16384, 20000, 60000};
	for (size_t i = 0; i < sizeof places / sizeof *places; i++) {
		char name[40];
		sprintf(name, "%d places", places[i]);
		R(name, snprintf(out, sizeof out, "%.*a|", places[i], 1.7));
		add(out, strlen(out));
		R(name, snprintf(out, sizeof out, "%#.*La|", places[i], 1.7L));
		add(out, strlen(out));
		R(name, snprintf(out, sizeof out, "%-70.*a|", places[i], -0.0));
		add(out, strlen(out));
		printf("%016llx\n", (unsigned long long)h);
	}
	R("largest", snprintf(0, 0, "%.2147483637a", 1.0));
	R("too large", snprintf(0, 0, "%.2147483647a", 1.0));
	R("wide field", snprintf(0, 0, "%2147483647a", 1.0));
	R("limit", snprintf(0, 0, "%.2147483640a", 1.0));
	R("limit", snprintf(0, 0, "%.2147483639a", -1.0));
}

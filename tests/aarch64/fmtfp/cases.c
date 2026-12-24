/* Deterministic decimal conversions. Case i depends only on its kind and i, so
 * a block can be repeated alone. Usage: cases KIND FIRST COUNT BLOCK [show]
 * Prints one hash per block, or every case of the range with "show". */
#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <math.h>
#include <monetary.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static uint64_t state;
static uint64_t next(void)
{
	uint64_t z = state += 0x9e3779b97f4a7c15;
	z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9;
	z = (z ^ z >> 27) * 0x94d049bb133111eb;
	return z ^ z >> 31;
}
static unsigned below(unsigned n) { return (next() >> 32) * n >> 32; }

union quad { long double f; struct { uint64_t lo, hi; } i; };
union dbl { double f; uint64_t i; };

static long double tens[4933];
static double small_tens[633]; /* 10^-324 .. 10^308 */
static char text[24000];
static wchar_t wide[24000];
static uint64_t hash;
static int show;

static void add(const void *p, size_t n)
{
	const unsigned char *s = p;
	uint64_t h = hash;
	for (; n >= 8; n -= 8, s += 8) {
		uint64_t w;
		memcpy(&w, s, 8);
		h = (h ^ w) * 0x9fb21c651e98df25;
		h ^= h >> 32;
	}
	while (n--) h = (h ^ *s++) * 0x100000001b3;
	hash = h ^ h >> 29;
}

static double pick_double(void)
{
	union dbl u;
	unsigned k;
	switch (below(10)) {
	case 0: case 1:
		u.i = next();
		return u.f;
	case 2: /* a power of two and its neighbours */
		u.f = scalbn(1, (int)below(2098) - 1074);
		u.i += (int)below(3) - 1;
		break;
	case 3: /* a power of ten and its neighbours */
		u.f = small_tens[below(633)];
		u.i += (int)below(5) - 2;
		break;
	case 4: /* few bits: exact ties at a short precision */
		u.f = scalbn((next() >> (40 + below(24))) | 1, -(int)below(24));
		break;
	case 5: /* decimal ties before the radix point */
		u.f = (below(20000) * 10.0 + 5) * small_tens[324 + below(12)];
		break;
	case 6: /* runs of nines */
		k = below(16);
		u.f = small_tens[324 + k] - scalbn(1, -(int)below(40));
		break;
	case 7:
		u.i = next() >> (12 + below(52)); /* subnormal */
		break;
	case 8:
		k = below(16);
		u.i = k == 0 ? 0x7ff0000000000000 : k == 1 ? 0x7ff8000000000001 : k == 2 ? 0x7ff0000000000001 : 0;
		break;
	default: /* moderate magnitude */
		u.i = (next() & 0x800fffffffffffff) | (uint64_t)(1023 - 40 + below(80)) << 52;
	}
	if (below(2)) u.i ^= 1ull << 63;
	return u.f;
}

static long double pick_quad(int extreme)
{
	union quad u;
	int k;
	switch (below(10)) {
	case 0:
		u.i.lo = next();
		u.i.hi = next();
		if (!extreme) u.i.hi = (u.i.hi & 0x8000ffffffffffff) | (uint64_t)(16383 - 1200 + below(2400)) << 48;
		return u.f;
	case 1: case 2:
		u.f = scalbnl(1, extreme ? (int)below(32878) - 16494 : (int)below(1200) - 600);
		k = (int)below(3) - 1;
		if (k < 0 && !u.i.lo) u.i.hi--;
		u.i.lo += k;
		break;
	case 3: case 4:
		k = below(extreme ? 4933 : 300);
		u.f = below(2) ? tens[k] : 1 / tens[k];
		k = (int)below(5) - 2;
		if (k < 0 && u.i.lo < 2) u.i.hi--;
		u.i.lo += k;
		break;
	case 5:
		u.f = scalbnl((next() >> below(63)) | 1, -(int)below(70));
		break;
	case 6: /* the value of a double */
		do u.f = pick_double(); while (u.f != u.f);
		return u.f;
	case 7:
		u.i.lo = next();
		u.i.hi = next() >> (16 + below(48));
		if (!extreme) u.i.hi |= (uint64_t)(16383 - 64 + below(128)) << 48;
		break;
	case 8:
		k = below(16);
		u.i.lo = k == 1 || k == 2;
		u.i.hi = k == 0 ? 0x7fffull << 48 : k == 1 ? 0x7fff8ull << 44 : k == 2 ? 0x7fffull << 48 : 0;
		break;
	default:
		u.i.lo = next();
		u.i.hi = (next() & 0x8000ffffffffffff) | (uint64_t)(16383 - 40 + below(160)) << 48;
	}
	if (below(2)) u.i.hi ^= 1ull << 63;
	return u.f;
}

/* Sizes of the pieces a small buffer passes on: the write boundaries. */
static ssize_t sink(void *c, const char *s, size_t n)
{
	int v = n;
	add(&v, sizeof v);
	add(s, n);
	if (show) printf("[%d]", v);
	return n;
}

static const int modes[] = { FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO };

static void record(uint64_t i, const char *what, int n, int bytes, int mode)
{
	int seen[3] = { n, errno, fetestexcept(FE_ALL_EXCEPT) };
	fesetround(FE_TONEAREST);
	add(seen, sizeof seen);
	if (bytes > 0) add(text, bytes);
	if (show) printf("%llu %s mode %d = %d errno %d except %x '%.*s'\n", (unsigned long long)i, what, mode,
			seen[0], seen[1], seen[2], bytes > 0 ? bytes : 0, text);
}

enum { DOUBLE, QUAD, POWERS, OTHER, KINDS };

static void one(int kind, uint64_t i)
{
	char f[40], what[160], *p = f;
	wchar_t wf[40];
	int isquad, prec, width, mode, n, bytes, conv;
	size_t cap = sizeof text;
	double d = 0;
	long double q = 0;
	union quad u;

	state = (i << 3 | kind) * 0xd1342543de82ef95;
	mode = below(4);
	isquad = kind == QUAD || (kind == POWERS && i % 34976 >= 2098) || (kind == OTHER && below(3) == 0);
	*p++ = '%';
	if (below(2)) {
		unsigned set = next();
		for (n = 0; n < 5; n++) if (set >> n & 1) *p++ = "#+ 0-"[n];
	}
	width = below(4) ? 0 : below(80);
	if (width) p += sprintf(p, "%d", width);
	n = below(isquad ? 400 : 1000);
	prec = n == 0 ? 100 + below(4900) : n < 20 ? 40 + below(360) : n < 200 ? -1 : (int)below(41);
	if (isquad && i % 9973 == 0) prec = 5000 + below(12000);
	if (prec >= 0) p += sprintf(p, ".%d", prec);
	if (isquad) *p++ = 'L';
	conv = "fFeEgGfeg"[below(9)];
	*p++ = conv;
	*p = 0;
	for (n = 0; n <= p - f; n++) wf[n] = f[n];

	if (kind == POWERS) { /* every power of two of both formats, in turn */
		n = i % 34976;
		if (isquad) q = scalbnl(1, n - 2098 - 16494);
		else d = scalbn(1, n - 1074);
	} else if (isquad) q = pick_quad(i % 4 == 0);
	else d = pick_double();
	if (!isquad && d == d) q = d;
	u.f = q;
	if (show) snprintf(what, sizeof what, "%s %016llx%016llx", f, (unsigned long long)u.i.hi, (unsigned long long)u.i.lo);

	n = kind == OTHER ? 1 + below(6) : 0;
	errno = 0;
	feclearexcept(FE_ALL_EXCEPT);
	fesetround(modes[mode]);
	if (n == 1) { /* wide */
		n = isquad ? swprintf(wide, 24000, wf, q) : swprintf(wide, 24000, wf, d);
		for (bytes = 0; bytes < n; bytes++) text[bytes] = wide[bytes];
	} else if (n == 2) { /* stream with a short buffer */
		static char buffer[64];
		int saved, except;
		FILE *s;
		fesetround(FE_TONEAREST);
		s = fopencookie(0, "w", (cookie_io_functions_t){ .write = sink });
		setvbuf(s, buffer, below(4) ? _IOFBF : _IONBF, 9 + below(50));
		fprintf(s, "%.*s", below(30), "abcdefghijklmnopqrstuvwxyzabcdef");
		errno = 0;
		feclearexcept(FE_ALL_EXCEPT);
		fesetround(modes[mode]);
		n = isquad ? fprintf(s, f, q) : fprintf(s, f, d);
		saved = errno;
		except = fetestexcept(FE_ALL_EXCEPT);
		fclose(s);
		errno = saved;
		feclearexcept(FE_ALL_EXCEPT);
		feraiseexcept(except);
		bytes = 0;
	} else if (n == 3 && !isquad) { /* ecvt, fcvt */
		int point = 77, sign = 77, digits = (int)below(40) - 3;
		if (d - d != 0) d = 1; /* not defined for these */
		/* fcvt turns a negative count into 1400; musl has 1500 bytes for it. */
		if (fabs(d) > 1e60 && digits < 0) digits = -digits;
		char *r = i & 1 ? ecvt(d, digits, &point, &sign) : fcvt(d, below(8) ? digits : (int)below(1100), &point, &sign);
		n = point * 2 + sign;
		bytes = strlen(r);
		memcpy(text, r, bytes);
		if (show) sprintf(what, "%s %016llx digits %d", i & 1 ? "ecvt" : "fcvt", (unsigned long long)u.i.hi, digits);
	} else if (n == 4 && !isquad) {
		int digits = below(8) ? below(40) : below(1200);
		gcvt(d, digits, text);
		n = bytes = strlen(text);
		if (show) sprintf(what, "gcvt %016llx digits %d", (unsigned long long)u.i.hi, digits);
	} else if (n == 5 && !isquad) {
		int left = below(12), right = below(40) ? below(20) : below(3000), w = below(40);
		char g[40];
		snprintf(g, sizeof g, "%%%d#%d.%dn", w, left, right);
		n = strfmon(text, sizeof text, g, d);
		bytes = n;
		if (show) sprintf(what, "strfmon %s %016llx", g, (unsigned long long)u.i.hi);
	} else {
		if (n) cap = below(60);
		n = isquad ? snprintf(text, cap, f, q) : snprintf(text, cap, f, d);
		bytes = n < 0 ? 0 : cap == 0 ? 0 : (size_t)n < cap ? n : (int)cap - 1;
		if (cap && n >= 0 && text[bytes]) hash++;
	}
	record(i, what, n, bytes, mode);
}

int main(int argc, char **argv)
{
	int kind = atoi(argv[1]), n;
	uint64_t i = strtoull(argv[2], 0, 10), end = i + strtoull(argv[3], 0, 10), block = strtoull(argv[4], 0, 10);
	long double x = 1;
	show = argc > 5;
	for (n = 0; n < 4933; n++, x *= 10) tens[n] = x;
	for (n = 0; n < 633; n++) small_tens[n] = n < 324 ? 1 / tens[324 - n] : tens[n - 324];
	while (i < end) {
		one(kind, i++);
		if (!show && i % block == 0) {
			printf("%llu %016llx\n", (unsigned long long)(i / block - 1), (unsigned long long)hash);
			hash = 0;
		}
	}
	puts("end");
	return 0;
}

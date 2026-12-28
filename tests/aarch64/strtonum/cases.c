/* Deterministic number conversions. Case i depends only on its kind and i, so
 * a block can be repeated alone. Usage: cases KIND FIRST COUNT BLOCK [show]
 * Prints one hash per block, or every case of the range with "show". */
#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include "../../strtod/hex-once.h"

static double by_atof(const char *s, char **end) { (void)end; return atof(s); }
HEX_ONCE_ONE(double, by_atof, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG)

static uint64_t state;
static uint64_t next(void)
{
	uint64_t z = state += 0x9e3779b97f4a7c15;
	z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9;
	z = (z ^ z >> 27) * 0x94d049bb133111eb;
	return z ^ z >> 31;
}
static unsigned below(unsigned n) { return (next() >> 32) * n >> 32; }

static const int MODES[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};
static char text[24000];
static wchar_t wide[256];
static size_t used;
static uint64_t hash;
static int show;

static void put(int c) { if (used < sizeof text - 1) text[used++] = c; text[used] = 0; }
static void puts_(const char *s) { while (*s) put(*s++); }
static void digits(unsigned n) { while (n--) put('0' + below(10)); }
static void number(long n)
{
	char t[24];
	int i = 0;
	if (n < 0) { put('-'); n = -n; }
	do t[i++] = '0' + n % 10; while (n /= 10);
	while (i) put(t[--i]);
}
static void add(const void *p, size_t n)
{
	const unsigned char *s = p;
	while (n--) hash = (hash ^ *s++) * 0x100000001b3;
	hash ^= hash >> 29;
}

/* One result: its bytes, the end offset, errno and the exception flags. */
static void note(const char *what, const void *p, size_t n, long end)
{
	int e = errno, f = fetestexcept(FE_ALL_EXCEPT);
	add(p, n); add(&end, sizeof end); add(&e, sizeof e); add(&f, sizeof f);
	if (show) {
		printf("%s:", what);
		for (size_t i = n; i--;) printf("%02x", ((const unsigned char *)p)[i]);
		printf(":%ld:%d:%x ", end, e, f);
	}
}
#define RUN(what, type, size, call) do { \
	errno = 0; feclearexcept(FE_ALL_EXCEPT); \
	type v = call; \
	note(what, &v, size, end ? end - text : -1); \
} while (0)
#define RUNW(what, type, size, call) do { \
	errno = 0; feclearexcept(FE_ALL_EXCEPT); \
	type v = call; \
	note(what, &v, size, wend ? wend - wide : -1); \
} while (0)

static void widen(void)
{
	size_t i;
	for (i = 0; i < used && i < 255; i++) wide[i] = (unsigned char)text[i];
	wide[i] = 0;
}

static void spaces_and_sign(void)
{
	static const char blank[] = " \t\n\v\f\r";
	if (!below(6)) for (unsigned n = below(4); n--;) put(blank[below(6)]);
	if (!below(3)) put("+-"[below(2)]);
	if (!below(80)) put("+- "[below(3)]);
}
static void rest(void)
{
	static const char other[] = "eExXpP.+- _gGzZ\t/:@[`{\x80\xff";
	if (!below(3)) for (unsigned n = below(4); n--;) put(other[below(sizeof other - 1)]);
}

/* Integers in every base, most of them near a limit or short. */
static void integers(void)
{
	static const char low[] = "0123456789abcdefghijklmnopqrstuvwxyz", high[] = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
	int radix = below(3) ? (int[]){10, 16, 8, 10}[below(4)] : 2 + (int)below(35);
	int base = radix, k = below(12);
	uint64_t v = next() >> below(64);
	char t[80];
	int n = 0;
	if (k == 0) v = (uint64_t)INT64_MAX + below(5) - 2;
	if (k == 1) v = UINT64_MAX - below(3);
	if (k == 2) v = UINT64_MAX / radix - 1 + below(3);
	if (k == 3) v = INT64_MAX / radix - 1 + below(3);
	if (k == 4) v = below(100);
	do t[n++] = (below(2) ? low : high)[v % radix]; while (v /= radix);
	spaces_and_sign();
	if (!below(6)) base = 0;
	if (radix == 16 && below(2)) puts_(below(2) ? "0x" : "0X");
	else if (radix == 8 && (base == 0 || below(2))) put('0');
	else if (!below(12)) puts_(below(2) ? "0" : "0x");
	if (!below(8)) for (unsigned z = below(70); z--;) put('0');
	while (n) put(t[--n]);
	if (!below(3)) for (unsigned z = below(3); z--;) put(low[below(radix)]);
	if (!below(12)) for (unsigned z = below(30); z--;) put(low[below(36)]);
	rest();
	if (!below(200)) base = (int[]){1, -1, 37, INT32_MIN}[below(4)];
	widen();
	if (show) printf("base %d \"%s\" ", base, text);
	char *end = 0;
	wchar_t *wend = 0;
	RUN("strtol", long, 8, strtol(text, &end, base));
	RUN("strtoul", unsigned long, 8, strtoul(text, &end, base));
	RUN("strtoll", long long, 8, strtoll(text, &end, base));
	RUN("strtoull", unsigned long long, 8, strtoull(text, &end, base));
	RUN("strtoimax", intmax_t, 8, strtoimax(text, &end, base));
	RUN("strtoumax", uintmax_t, 8, strtoumax(text, &end, base));
	RUNW("wcstol", long, 8, wcstol(wide, &wend, base));
	RUNW("wcstoul", unsigned long, 8, wcstoul(wide, &wend, base));
	RUNW("wcstoll", long long, 8, wcstoll(wide, &wend, base));
	RUNW("wcstoull", unsigned long long, 8, wcstoull(wide, &wend, base));
	RUNW("wcstoimax", intmax_t, 8, wcstoimax(wide, &wend, base));
	RUNW("wcstoumax", uintmax_t, 8, wcstoumax(wide, &wend, base));
	end = 0;
	RUN("null", long, 8, strtol(text, 0, base));
	/* The ato functions are undefined for a number out of range. */
	if (used < 9) {
		RUN("atoi", int, 4, atoi(text));
		RUN("atol", long, 8, atol(text));
		RUN("atoll", long long, 8, atoll(text));
	}
}

static void reals(void)
{
	char *end = 0;
	wchar_t *wend = 0;
	if (show) printf("\"%.200s\"%s ", text, used > 200 ? "..." : "");
	for (int m = 0; m < 4; m++) {
		fesetround(MODES[m]);
		RUN("f", float, 4, strtof(text, &end));
		RUN("d", double, 8, strtod(text, &end));
		RUN("L", long double, 16, strtold(text, &end));
	}
	/* One of the other users in a random mode. */
	fesetround(MODES[below(4)]);
	switch (below(8)) {
	case 0: end = 0; RUN("null", double, 8, strtod(text, 0)); break;
	case 1: end = 0; RUN("atof", double, 8, once_by_atof(text, 0)); break;
	case 2: if (used < 255) { widen(); RUNW("wcstod", double, 8, wcstod(wide, &wend)); } break;
	case 3: if (used < 255) { widen(); RUNW("wcstold", long double, 16, wcstold(wide, &wend)); } break;
	case 4: if (used < 255) { widen(); RUNW("wcstof", float, 4, wcstof(wide, &wend)); } break;
	default: {
		/* Fields with a width, and suppressed ones, which musl does not round. */
		static const char *const forms[] = {"%f%n", "%lf%n", "%Lf%n", "%*f%n", "%*lf%n", "%*Lf%n",
			"%3f%n", "%7lf%n", "%12Lf%n", "%*4f%n", "%*9lf%n"};
		static const unsigned char kinds[] = {0, 1, 2, 3, 3, 3, 0, 1, 2, 3, 3};
		int k = below(11), n = -1, r;
		float f = 7; double d = 7; long double l = 7;
		struct hex_once h;
		int changed = k == 0 ? hex_once_item(&h, text, FLT_MANT_DIG, FLT_MIN_EXP - FLT_MANT_DIG)
			: k == 1 ? hex_once_item(&h, text, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG)
			: k == 2 ? hex_once_item(&h, text, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG) : 0;
		const char *s = text;
		if ((changed = HEX_ONCE(changed))) { s = h.text; fesetround(h.mode); }
		errno = 0; feclearexcept(FE_ALL_EXCEPT);
		r = kinds[k] == 0 ? sscanf(s, forms[k], &f, &n) : kinds[k] == 1 ? sscanf(s, forms[k], &d, &n)
			: kinds[k] == 2 ? sscanf(s, forms[k], &l, &n) : sscanf(s, forms[k], &n);
		if (changed) n = h.end;
		note(forms[k], &r, 4, n);
		note("f", &f, 4, 0); note("d", &d, 8, 0); note("L", &l, 16, 0);
	} }
	fesetround(FE_TONEAREST);
}

static void exponent(int range)
{
	put(below(4) ? 'e' : 'E');
	if (!below(4)) put('+');
	number((long)below(2 * range + 1) - range);
}

/* Short decimals, as programs write them. */
static void shorts(void)
{
	unsigned n = 1 + below(below(3) ? 8 : 24), point = below(n + 1);
	spaces_and_sign();
	if (!below(10)) for (unsigned z = below(30); z--;) put('0');
	for (unsigned i = 0; i < n; i++) {
		if (i == point && below(3)) put('.');
		put('0' + (below(8) ? below(10) : below(2) ? 0 : 9));
	}
	if (!below(6)) for (unsigned z = below(40); z--;) put('0');
	switch (below(8)) {
	case 0: case 1: exponent(30); break;
	case 2: exponent(400); break;
	/* musl takes most of the time of all cases for these. */
	case 3: exponent(below(16) ? 40 : 5100); break;
	}
	rest();
	reals();
}

/* Specials, hexadecimal, malformed and extreme inputs. */
static void odd(void)
{
	static const char *const words[] = {"inf", "infinity", "INFINITY", "infinit", "in", "nan", "NaN(", "nan()", "nan(12ab_)", "nan(1 )",
		".", "-.", ".e1", "0x", "0x.", "0x.p1", "0xp1", "e5", "1e", "1e+", "1e-", "1e+x", "1.e1", ".5e", "0e999999999999999999999",
		"1e99999999999999999999", "1e-99999999999999999999", "0x1p99999999999999", "0x1p-99999999999999", "0.0000", "", "-", "+0", "-0.0e-5",
		"4.9406564584124654e-324", "2.4703282292062327e-324", "2.4703282292062328e-324", "2.2250738585072011e-308", "2.2250738585072014e-308",
		"1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "3.4028235e38", "3.4028236e38", "1.1754943e-38", "1.4e-45", "7e-46",
		"1.18973149535723176508575932662800702e4932", "1.18973149535723176508575932662800708e4932", "3.36210314311209350626267781732175260e-4932",
		"6.47517511943802511092443895822764655e-4966", "3.2375875597190125554622194791138232e-4966", "3.2375875597190125554622194791138233e-4966"};
	switch (below(4)) {
	case 0:
		spaces_and_sign();
		puts_(words[below(sizeof words / sizeof *words)]);
		rest();
		break;
	case 1: {
		static const char hex[] = "0123456789abcdefABCDEF";
		unsigned n = 1 + below(40), point = below(n + 1);
		spaces_and_sign();
		puts_(below(2) ? "0x" : "0X");
		for (unsigned i = 0; i < n; i++) {
			if (i == point && below(3)) put('.');
			put(below(4) ? hex[below(22)] : '0');
		}
		if (below(3)) { put(below(2) ? 'p' : 'P'); number((long)below(4) ? (long)below(300) - 150 : (long)below(34000) - 17000); }
		rest();
		break;
	}
	case 2: /* zeros and an exponent that cancel out */
	{
		unsigned z = below(400);
		int in_front = below(2);
		if (!below(20)) z = below(6000);
		if (in_front) puts_("0.");
		else digits(1 + below(5));
		for (unsigned i = z; i--;) put('0');
		if (in_front) digits(1 + below(25));
		put('e');
		number((in_front ? (long)z : -(long)z) + (long)below(40) - 20);
		break;
	}
	default:
		spaces_and_sign();
		digits(1 + below(60));
		if (below(2)) { put('.'); digits(below(900)); }
		if (below(2)) exponent(below(4) ? 300 : 5100);
		rest();
	}
	reals();
}

/* Exact decimal expansions of (2m+1)*2^e: ties of a format, and next to them. */
static void ties(void)
{
	static uint32_t limb[1400];
	int precision = (int[]){24, 53, 113}[below(3)], count = 0, e, bits = precision + 1;
	/* Subnormal ties have fewer bits. */
	int lowest = precision == 24 ? -150 : precision == 53 ? -1075 : -16495;
	int highest = precision == 24 ? 128 : precision == 53 ? 1024 : 16384;
	unsigned __int128 m = (unsigned __int128)next() << 64 | next();
	if (!below(4)) { e = lowest; bits = 1 + below(precision); }
	else if (!below(3)) e = below(highest - bits - lowest + 1) + lowest;
	else e = -(int)below(120) + (int)below(30);
	/* The longest ones take most of the time. */
	if (precision == 113 && (e < -1200 || e > 1200) && below(24)) { e = -(int)below(200); bits = 114; }
	m = m >> (128 - bits) | (unsigned __int128)1 << (bits - 1) | 1;
	if (!below(12)) m |= ((unsigned __int128)1 << (bits - 1)) - 1;
	do limb[count++] = m % 1000000000; while (m /= 1000000000);
	for (int left = e < 0 ? -e : e; left;) {
		int step = left < (e < 0 ? 13 : 29) ? left : e < 0 ? 13 : 29;
		uint64_t by = 1, carry = 0;
		for (int i = 0; i < step; i++) by *= e < 0 ? 5 : 2;
		for (int i = 0; i < count; i++) {
			carry += limb[i] * by;
			limb[i] = carry % 1000000000;
			carry /= 1000000000;
		}
		while (carry) { limb[count++] = carry % 1000000000; carry /= 1000000000; }
		left -= step;
	}
	if (below(2)) put('-');
	size_t start = used;
	for (int i = count; i--;) for (uint32_t unit = 100000000; unit; unit /= 10) put('0' + limb[i] / unit % 10);
	size_t zeros = start;
	while (text[zeros] == '0') zeros++;
	memmove(text + start, text + zeros, used - zeros + 1);
	used -= zeros - start;
	long tens = e < 0 ? e : 0;
	switch (below(6)) {
	case 0: case 1: break;
	case 2: for (unsigned z = below(1200); z--; tens--) put('0'); put('1'); tens--; break;
	case 3: for (size_t i = used; i-- > start;) { if (text[i] != '0') { text[i]--; break; } text[i] = '9'; } break;
	case 4: text[used - 1]++; if (text[used - 1] > '9') text[used - 1] = '9'; break;
	case 5: { /* only the first digits */
		size_t keep = below(2) ? 1 + below(40) : 36 + below(4);
		if (used - start <= keep) break;
		tens += used - start - keep;
		used = start + keep;
		text[used] = 0;
		/* Half of them just above the tie instead of below it. */
		if (below(2) && text[used - 1] != '9') text[used - 1]++;
	} }
	if (below(2)) {
		/* A radix point somewhere, and the exponent that makes up for it. */
		size_t at = start + below(used - start);
		tens += used - at;
		memmove(text + at + 1, text + at, used - at + 1);
		text[at] = '.';
		used++;
	}
	if (tens || below(2)) { put('e'); number(tens); }
	reals();
}

int main(int argc, char **argv)
{
	static void (*const kinds[])(void) = {integers, shorts, odd, ties};
	if (argc < 5) return 2;
	int kind = atoi(argv[1]);
	long first = atol(argv[2]), count = atol(argv[3]), block = atol(argv[4]);
	show = argc > 5;
	for (long i = first; i < first + count; i++) {
		state = (uint64_t)i * 0x2545f4914f6cdd1d + kind;
		next();
		used = 0;
		text[0] = 0;
		if (show) printf("%ld ", i);
		kinds[kind]();
		if (show) putchar('\n');
		if ((i + 1 - first) % block == 0) {
			if (!show) printf("%016" PRIx64 "\n", hash);
			hash = 0;
		}
	}
	puts("end");
	return 0;
}

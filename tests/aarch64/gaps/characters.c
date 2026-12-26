/* Character classes over all code points, collation, and the conversions ecvt,
   fcvt, gcvt and strfmon. A record is a hash or a result. */
#include "gaps.h"
#include <ctype.h>
#include <float.h>
#include <limits.h>
#include <locale.h>
#include <math.h>
#include <monetary.h>
#include <wchar.h>
#include <wctype.h>

const unsigned short **__ctype_b_loc(void);
const int32_t **__ctype_tolower_loc(void), **__ctype_toupper_loc(void);
size_t __ctype_get_mb_cur_max(void);

static uint64_t h = 14695981039346656037u, seed = 1;
static void add(const void *p, size_t n)
{
	for (size_t i = 0; i < n; i++) h = (h ^ ((const unsigned char *)p)[i]) * 1099511628211u;
}
static void number(long v) { add(&v, sizeof v); }
static void text(const char *s) { add(s, strlen(s) + 1); }
static void record(const char *what)
{
	printf("%s %016llx\n", what, (unsigned long long)h);
	h = 14695981039346656037u;
}
static uint32_t rnd(void)
{
	seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
	return seed >> 11;
}

static int (*const narrow[])(int) = {isalnum, isalpha, isascii, isblank, iscntrl, isdigit, isgraph, islower,
	isprint, ispunct, isspace, isupper, isxdigit, tolower, toupper, toascii};
static int (*const narrow_l[])(int, locale_t) = {isalnum_l, isalpha_l, isblank_l, iscntrl_l, isdigit_l, isgraph_l,
	islower_l, isprint_l, ispunct_l, isspace_l, isupper_l, isxdigit_l, tolower_l, toupper_l};
static int (*const wide[])(wint_t) = {iswalnum, iswalpha, iswblank, iswcntrl, iswdigit, iswgraph, iswlower,
	iswprint, iswpunct, iswspace, iswupper, iswxdigit};
static int (*const wide_l[])(wint_t, locale_t) = {iswalnum_l, iswalpha_l, iswblank_l, iswcntrl_l, iswdigit_l,
	iswgraph_l, iswlower_l, iswprint_l, iswpunct_l, iswspace_l, iswupper_l, iswxdigit_l};
#define COUNT(a) (sizeof a / sizeof *a)

static void classes(void)
{
	locale_t l = newlocale(LC_ALL_MASK, "C.UTF-8", 0);
	for (size_t f = 0; f < COUNT(narrow) + COUNT(narrow_l); f++) {
		for (int k = -70000; k < 70000; k++) {
			int c = k < -66000 ? INT_MIN + k + 70000 : k > 66000 ? INT_MAX - 70000 + k + 1 : k;
			long r = f < COUNT(narrow) ? narrow[f](c) : narrow_l[f - COUNT(narrow)](c, l);
			/* Only zero or not is promised, but the values agree too. */
			number(r);
		}
		char name[20];
		sprintf(name, "narrow %zu", f);
		record(name);
	}
	for (int c = -128; c < 256; c++) {
		number((*__ctype_b_loc())[c]);
		number((*__ctype_tolower_loc())[c]);
		number((*__ctype_toupper_loc())[c]);
	}
	record("tables");
	for (size_t f = 0; f < COUNT(wide) + 6; f++) {
		for (unsigned k = 0; k < 0x130000; k++) {
			wint_t c = k < 0x118000 ? k : k < 0x124000 ? 0x80000000u - 0x11e000 + k : 0u - 0x130000 + k;
			switch (f) {
			default: number(wide[f](c)); if (k % 7 == 0) number(wide_l[f](c, l)); break;
			case COUNT(wide): number(towlower(c)); if (k % 7 == 0) number(towlower_l(c, l)); break;
			case COUNT(wide) + 1: number(towupper(c)); if (k % 7 == 0) number(towupper_l(c, l)); break;
			case COUNT(wide) + 2: number(wcwidth(c)); break;
			case COUNT(wide) + 3: number(iswctype(c, k % 15)); number(iswctype_l(c, k % 13, l)); break;
			case COUNT(wide) + 4: number(towctrans(c, (wctrans_t)(uintptr_t)(k % 4))); break;
			case COUNT(wide) + 5: number(wctob(c)); number(btowc(c)); break;
			}
		}
		char name[20];
		sprintf(name, "wide %zu", f);
		record(name);
	}
	static const char *const names[] = {"alnum", "alpha", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
		"space", "upper", "xdigit", "", "alnu", "alnumx", "Alnum", "toupper", "tolower", "xdigi", "tolowe", "tolowers"};
	for (size_t i = 0; i < COUNT(names); i++)
		printf("%s %lu %lu %p %p\n", names[i], wctype(names[i]), wctype_l(names[i], l), (void *)wctrans(names[i]), (void *)wctrans_l(names[i], l));
	printf("bytes %zu\n", __ctype_get_mb_cur_max());
	freelocale(l);
}

static void collation(void)
{
	static const wchar_t set[] = {'a', 'b', 'A', 0xe9, 0x3042, 0x1f600, -1, 0x7fffffff, 1};
	locale_t l = newlocale(LC_ALL_MASK, "C.UTF-8", 0);
	for (int i = 0; i < 40000; i++) {
		char a[12], b[12], d[12];
		wchar_t w[12], v[12], e[12];
		int n = rnd() % 10, m = rnd() % 10, room = rnd() % 13;
		for (int k = 0; k < n; k++) a[k] = "ab\xc3\xa9\xff\x01"[rnd() % 6], w[k] = set[rnd() % 9];
		for (int k = 0; k < m; k++) b[k] = "ab\xc3\xa9\xff\x01"[rnd() % 6], v[k] = set[rnd() % 9];
		if (rnd() % 2) memcpy(b, a, 12), memcpy(v, w, sizeof w), m = n;
		a[n] = b[m] = w[n] = v[m] = 0;
		memset(d, 0x5a, sizeof d);
		memset(e, 0x5a, sizeof e);
		number((strcoll(a, b) > 0) - (strcoll(a, b) < 0));
		number((strcoll_l(a, b, l) > 0) - (strcoll_l(a, b, l) < 0));
		number((wcscoll(w, v) > 0) - (wcscoll(w, v) < 0));
		number((wcscoll_l(w, v, l) > 0) - (wcscoll_l(w, v, l) < 0));
		number(i & 1 ? strxfrm(d, a, room > 12 ? 12 : room) : strxfrm_l(d, a, room > 12 ? 12 : room, l));
		number(i & 1 ? wcsxfrm(e, w, room > 12 ? 12 : room) : wcsxfrm_l(e, w, room > 12 ? 12 : room, l));
		/* What strxfrm leaves without room is unspecified, but not beyond it. */
		add(d, n < room ? 12 : 0);
		add(e, sizeof e);
		number(wcswidth(w, room));
	}
	record("collation");
	freelocale(l);
}

static double value(void)
{
	static const double set[] = {0, 1, 9.5, 9.995, 0.5, 0.05, 0.0951, 99.95, 999999.5, 1e15, 123456789012345678., 1e-5, 1e-4, 5e-324, DBL_MAX, DBL_MIN, 1e22, 1e23};
	double x = rnd() % 3 ? (rnd() % 100000) / pow(10, rnd() % 12) : rnd() % 2 ? set[rnd() % COUNT(set)] : ldexp(rnd(), (int)(rnd() % 1900) - 1000);
	return rnd() % 3 ? x : -x;
}
static void decimals(void)
{
	static char big[2000];
	for (int i = 0; i < 60000; i++) {
		double x = value();
		int n = rnd() % 8 ? (int)(rnd() % 24) - 2 : (int[]){INT_MIN, INT_MIN + 1, INT_MAX, 1399, 1400, 1401, 320, -1}[rnd() % 8];
		int dp = 77, sign = 77;
		/* musl has no room for the terminator of 16 digits. */
		if (n != 16) text(ecvt(x, n, &dp, &sign));
		number(dp); number(sign);
		dp = sign = 77;
		/* musl's buffer is too small for these, and its %g overflows. */
		if (fabs(x) > 1e80 && (n < 0 || n > 1000)) n = 1000;
		if (n - (int)floor(x ? log10(fabs(x)) : 0) != 15) text(fcvt(x, n, &dp, &sign));
		number(dp); number(sign);
		if (n != INT_MAX) text(gcvt(x, n, big));
	}
	record("decimals");
	static const double odd[] = {INFINITY, -INFINITY, NAN, -0.0};
	for (int i = 0; i < 4; i++) for (int n = -1; n < 3; n++) S("gcvt", gcvt(odd[i], n, big));
}

static void money(void)
{
	static const char *const parts[] = {"%n", "%i", "%%", "abc", "%=*n", "%^n", "%(n", "%+n", "%!n", "%-20n", "%20n", "%#8n", "%.0n", "%.3i",
		"%=*^(-!25#3.7n", "%=%12i", "%0i", "%05#2.1n", "%-#5n", "%5#5.5i"};
	locale_t l = newlocale(LC_ALL_MASK, "C.UTF-8", 0);
	char out[80], form[120];
	for (int i = 0; i < 40000; i++) {
		form[0] = 0;
		for (int k = rnd() % 4; k >= 0; k--) strcat(form, parts[rnd() % COUNT(parts)]);
		memset(out, 0x5a, sizeof out);
		size_t room = rnd() % 4 ? rnd() % 40 : 79;
		double a = value(), b = value(), c = value();
		errno = 0;
		number(i & 1 ? strfmon(out, room, form, a, b, c, 1.) : strfmon_l(out, room, l, form, a, b, c, 1.));
		number(errno);
		add(out, sizeof out);
	}
	record("strfmon");
	double x = 1234.5;
	R("infinite", strfmon(out, 79, "%n|%10i|", INFINITY, NAN));
	puts(out);
	R("large room", strfmon(out, SIZE_MAX, "a%nb%%", x));
	printf("%.10s\n", out);
	R("too wide", strfmon(out, 79, "%2147483640n", x));
	R("widest", strfmon(out, 79, "%2147483647n", x));
	freelocale(l);
}

int main(void)
{
	setvbuf(stdout, 0, _IOLBF, 0);
	classes();
	collation();
	decimals();
	money();
	printf("locale %s\n", setlocale(LC_ALL, "C.UTF-8"));
	for (int c = -300; c < 300; c++) number(btowc(c));
	for (int c = 0; c < 0x11000; c++) number(wctob(c));
	record("bytes");
	printf("bytes %zu\n", __ctype_get_mb_cur_max());
}

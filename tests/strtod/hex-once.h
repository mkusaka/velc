/* musl 1.2.6 rounds a hexadecimal number twice where fewer than 32 bits are wanted
 * (floatscan.c hexfloat, M27). hex_once writes another number that musl rounds once
 * and that has the same answer: the first 32 significant bits, the last one set for
 * all that is dropped. For 31 bits to nearest, those 32 are one too few, but the
 * half and what is behind it are known, so the direction is.
 *
 * In binary128 musl also takes all that is behind 29 digits for the half of the last
 * one. If the first digit is 1, that is the half of the result. Twice the number has
 * one more bit in 29 digits, so there it is only less than the half.
 *
 * musl also leaves errno alone for a hexadecimal number that overflows, unless its
 * exponent without the digits is too large already (M105), and for most of those with
 * a result below the smallest normal number that is not the number itself (M106).
 * hex_silent and hex_underflow find these.
 *
 * With this header strtof and its relatives take the other number in a library that
 * rounds twice, and set ERANGE in one that leaves errno alone. tests/musl-bugs shows
 * that velc is not such a library. A test that knows its library defines
 * HEX_ONCE(changed) to say whether the other number is used, and HEX_RANGE(silent)
 * and HEX_TINY(underflow) to say whether errno is set. */
#ifndef HEX_ONCE_H
#define HEX_ONCE_H
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <locale.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include <wctype.h>

/* After hex_once also what musl looks at for overflow: its exponent, and those of
 * the highest and the lowest bit. There are no digits if the text is no hexadecimal number, or zero. */
struct hex_once { char text[64]; size_t end; int mode, open; long long digits, exponent, top, low; };

static int hex_digit(int c)
{
	return c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : -1;
}
static void hex_write(struct hex_once *h, int negative, unsigned __int128 v, int digits, long long e)
{
	char *p = h->text, t[24];
	int n = 0;
	if (negative) *p++ = '-';
	*p++ = '0', *p++ = 'x';
	while (digits--) *p++ = "0123456789abcdef"[(int)(v >> (4 * digits)) & 15];
	*p++ = 'p';
	if (e < 0) *p++ = '-', e = -e;
	do t[n++] = '0' + e % 10; while (e /= 10);
	while (n) *p++ = t[--n];
	*p = 0;
}
/* 0 if musl rounds the number at s once. emin is the exponent of the lowest bit. */
static int hex_once(struct hex_once *h, const char *s, int bits, int emin)
{
	const char *p = s, *q;
	unsigned __int128 v = 0, all = 0;
	long long count = 0, point = 0, e = 0, low = 0, top, precision;
	int negative, radix = 0, more = 0, behind = 0, width = 1, d;
	h->mode = fegetround();
	h->open = 0, h->digits = 0;
	while (*p == ' ' || (*p >= '\t' && *p <= '\r')) p++;
	negative = *p == '-';
	if (*p == '+' || *p == '-') p++;
	if (p[0] != '0' || (p[1] | 32) != 'x') return 0;
	for (p += 2;; p++) {
		if (*p == '.' && !radix) { radix = 1; if (count) point = count; continue; }
		if ((d = hex_digit((unsigned char)*p)) < 0) break;
		if (!count && !d) { point -= radix; continue; }
		if (count < 9) v = v * 16 + d; else more |= d != 0;
		if (d) low = __builtin_ctz(d) - 4 * (count + 1);
		if (count < 30) all = all * 16 + d; else behind |= d != 0;
		count++;
	}
	if (!count) return 0;
	if (!radix) point = count;
	if ((*p | 32) == 'p') {
		q = p + 1;
		int down = *q == '-';
		if (*q == '+' || *q == '-') q++;
		if (*q >= '0' && *q <= '9') {
			for (; *q >= '0' && *q <= '9'; q++) if (e < 1000000000) e = e * 10 + *q - '0';
			if (down) e = -e;
			p = q;
		} else h->open = 1;
	}
	h->end = p - s;
	/* Far outside of every format musl looks at the exponent only. */
	if (e > 100000000 || e < -100000000) return 0;
	for (; count < 9; count++) v *= 16;
	while (v >> (32 + width)) width++;
	top = e + 4 * point - 5 + width;
	h->digits = count, h->exponent = e + 4 * point - 32, h->top = top, h->low = e + 4 * point + low;
	if (top >= LDBL_MAX_EXP) return 0;
	precision = top - emin + 1 < bits ? top - emin + 1 : bits;
	if (LDBL_MANT_DIG == 113 && precision == 113 && width == 1 && h->mode == FE_TONEAREST && count > 29) {
		if (!(all & 15) && !behind) return 0;
		hex_write(h, negative, (all | behind) * 2, 30, e + 4 * point - 121);
		return 1;
	}
	if (precision > 31 || !(more || v & ((1 << width) - 1))) return 0;
	v >>= width;
	if (precision == 31 && h->mode == FE_TONEAREST)
		h->mode = !(v & 1) ? FE_TOWARDZERO : negative ? FE_DOWNWARD : FE_UPWARD;
	hex_write(h, negative, (v | 1) << width, 9, e + 4 * point - 36);
	return 1;
}
static __attribute__((unused)) int hex_once_wide(struct hex_once *h, const wchar_t *w, int bits, int emin)
{
	static char s[40000];
	size_t n = 0;
	h->digits = 0;
	do s[n] = iswspace(w[n]) ? ' ' : w[n] >= 0 && w[n] < 128 ? w[n] : '?'; while (w[n] && ++n < sizeof s);
	return n < sizeof s && hex_once(h, s, bits, emin);
}

/* Whether the number overflows and musl leaves errno alone. */
static __attribute__((unused)) int hex_silent(const struct hex_once *h, int bits, int emin, int infinite)
{
	return h->digits && h->exponent <= -emin && (infinite || h->top >= 3 - emin - bits);
}
/* Whether the result is not the number and is below the smallest normal number `least`. */
#define hex_underflow(h, type, x, bits, emin) ({ \
	/* Bytes, since a comparison with a subnormal number can raise a flag. */ \
	const type least = HEX_LEAST(bits), other = -least; \
	const size_t size = (bits) == 64 ? 10 : sizeof least; \
	hex_tiny(h, bits, emin, !memcmp(&x, &least, size) || !memcmp(&x, &other, size)); })
#define HEX_LEAST(bits) ((bits) == FLT_MANT_DIG ? FLT_MIN : (bits) == DBL_MANT_DIG ? DBL_MIN : LDBL_MIN)
static __attribute__((unused)) int hex_tiny(const struct hex_once *h, int bits, int emin, int rounded_up)
{
	return h->digits && h->top < emin + bits - 1 && h->low < emin && !rounded_up;
}

/* The same for an item of scanf, which fails without the digits of an exponent. */
static __attribute__((unused)) int hex_once_item(struct hex_once *h, const char *s, int bits, int emin)
{
	return hex_once(h, s, bits, emin) && !h->open;
}

#ifndef HEX_ONCE
static int rounds_twice;
static __attribute__((constructor)) void find_rounds_twice(void)
{
	int mode = fegetround();
	fesetround(FE_UPWARD);
	rounds_twice = strtof("0x1ffffff0f", 0) != 0x1p33f;
	fesetround(mode);
	feclearexcept(FE_ALL_EXCEPT);
}
#define HEX_ONCE(changed) ((changed) && rounds_twice)
#endif

#ifndef HEX_RANGE
static int leaves_errno;
static __attribute__((constructor)) void find_leaves_errno(void)
{
	errno = 0;
	leaves_errno = strtof("0x1p128", 0) == __builtin_inff() && errno != ERANGE;
	errno = 0;
	feclearexcept(FE_ALL_EXCEPT);
}
#define HEX_RANGE(silent) ((silent) && leaves_errno)
#define HEX_TINY(underflow) ((underflow) && leaves_errno)
#endif

#define HEX_ONCE_ONE(type, name, bits, emin) \
static __attribute__((unused)) type once_##name(const char *s, char **end) \
{ \
	struct hex_once h; \
	int changed = hex_once(&h, s, bits, emin); \
	type x; \
	if (HEX_ONCE(changed)) { \
		int mode = fegetround(); \
		fesetround(h.mode); \
		x = name(h.text, 0); \
		fesetround(mode); \
		if (end) *end = (char *)s + h.end; \
	} else x = name(s, end); \
	if (HEX_RANGE(hex_silent(&h, bits, emin, __builtin_isinf(x)))) errno = ERANGE; \
	if (HEX_TINY(hex_underflow(&h, type, x, bits, emin))) errno = ERANGE; \
	return x; \
}
#define HEX_ONCE_WIDE(type, name, bits, emin) \
static __attribute__((unused)) type once_##name(const wchar_t *s, wchar_t **end) \
{ \
	struct hex_once h; \
	wchar_t w[sizeof h.text]; \
	int changed = hex_once_wide(&h, s, bits, emin); \
	type x; \
	if (HEX_ONCE(changed)) { \
		int mode = fegetround(); \
		for (size_t i = 0; i < sizeof h.text; i++) w[i] = (unsigned char)h.text[i]; \
		fesetround(h.mode); \
		x = name(w, 0); \
		fesetround(mode); \
		if (end) *end = (wchar_t *)s + h.end; \
	} else x = name(s, end); \
	if (HEX_RANGE(hex_silent(&h, bits, emin, __builtin_isinf(x)))) errno = ERANGE; \
	if (HEX_TINY(hex_underflow(&h, type, x, bits, emin))) errno = ERANGE; \
	return x; \
}
HEX_ONCE_ONE(float, strtof, FLT_MANT_DIG, FLT_MIN_EXP - FLT_MANT_DIG)
HEX_ONCE_ONE(double, strtod, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG)
HEX_ONCE_ONE(long double, strtold, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG)
HEX_ONCE_WIDE(float, wcstof, FLT_MANT_DIG, FLT_MIN_EXP - FLT_MANT_DIG)
HEX_ONCE_WIDE(double, wcstod, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG)
HEX_ONCE_WIDE(long double, wcstold, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG)
#define strtof(s, end) once_strtof(s, end)
#define strtod(s, end) once_strtod(s, end)
#define strtold(s, end) once_strtold(s, end)
#define wcstof(s, end) once_wcstof(s, end)
#define wcstod(s, end) once_wcstod(s, end)
#define wcstold(s, end) once_wcstold(s, end)
#endif

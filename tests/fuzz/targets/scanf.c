/* wide?, format, 0, input. Every argument is a pointer to memory that holds any result. */
#define _GNU_SOURCE
#include <float.h>
#include <limits.h>
#include <locale.h>
#include <stdio.h>
#include <wchar.h>
#include "fuzz.h"
#if LDBL_MANT_DIG == 64
#define HEX_ONCE(changed) (0 && (changed))
#else
#define HEX_ONCE(changed) instead("hex-twice", changed)
#endif
#define HEX_RANGE(silent) 0 /* velc leaves errno alone there as well */
#define HEX_TINY(underflow) 0
#define DEC_TINY(underflow) 0
#include "../../strtod/hex-once.h"

const char *const fuzz_words[] = {"%d", "%i", "%u", "%x", "%o", "%hhd", "%hd", "%ld", "%lld", "%jd", "%zu", "%td", "%f", "%lf", "%Lf", "%a", "%s", "%5s", "%ls", "%S", "%c", "%3c", "%lc", "%[a-z]", "%[^]]", "%[]-a]", "%l[^,]",
	"%*d", "%*s", "%2$d", "%1$s", "%n", "%hhn", "%p", "%%", " ", "0x", "0x1p3", "nan(", "infinity", "1e", "-", "+", "\xc3\xa9", "99999999999999999999", 0};
const size_t fuzz_max = 220;
void fuzz_setup(void) { setlocale(LC_ALL, "C.UTF-8"); }

enum { ARGS = 9, SIZE = 1040 };
static int digit(int c) { return c >= '0' && c <= '9'; }
/* The conversions of a format to float, double and long double (0, 1, 2) that store a value: the
 * place of the %, the arguments taken before it, the one for the value and the width or 0. */
static struct real { int from, before, to, type; unsigned long width; } reals[220];
static int real_count;
enum { FINE, ARGUMENTS, ALLOCATION, WIDTH, END };
/* Reads a format as musl does, up to the first conversion that it refuses. The worst thing decides:
 * nobody may run a format that asks for more pointers, whatever else is wrong with it. */
static int judge(const unsigned char *p, int is_wide)
{
	int next = 0, allocation = 0, wide_field = 0;
	real_count = 0;
	for (const unsigned char *format = p; *p; p++) {
		if (*p != '%') continue;
		struct real real = {p - format, next, next, 0, 0};
		if (*++p == '%') continue;
		int stores = *p != '*';
		if (!stores) p++;
		else if (digit(*p) && p[1] == '$') {
			/* The number counts from the next argument, not from the first one. */
			if (*p == '0' || next + (*p - '0') > ARGS) return ARGUMENTS;
			real.to = next + *p - '1';
			p += 2;
		} else if (++next > ARGS) return ARGUMENTS;
		unsigned long width = 0;
		for (; digit(*p); p++) if ((width = width * 10 + *p - '0') > INT_MAX) wide_field = 1, width = INT_MAX;
		real.width = width;
		if (*p == 'm') allocation |= stores, p++;
		int length = *p && strchr("hljztL", *p);
		if (length) {
			p++;
			real.type = p[-1] == 'L' ? 2 : p[-1] == 'l' && *p != 'l' ? 1 : -1;
			if ((p[-1] == 'h' || p[-1] == 'l') && *p == p[-1]) p++;
		}
		if (!*p || !strchr("diouxaefgAEFGXsc[SCpn", *p)) {
			/* The narrow functions take any character behind a length, also the end. */
			if (is_wide || !length) break;
			if (!*p) return allocation ? ALLOCATION : wide_field ? WIDTH : END;
		}
		if (stores && real.type >= 0 && (LDBL_MANT_DIG != 64 || real.type != 2)
			&& *p && strchr("aefgAEFG", *p)) reals[real_count++] = real;
		if (*p == '[') {
			p++;
			if (*p == '^') p++;
			if (*p == ']') p++;
			while (*p && *p != ']') p++;
			if (!*p) break;
		}
	}
	return allocation ? ALLOCATION : wide_field ? WIDTH : FINE;
}
/* musl rounds some hexadecimal numbers twice (M27). Its worker looks up where the number of such a
 * conversion begins, by the same format up to there and %n. An argument with the value that strtod
 * and its relatives in musl give for that text gets the one of the number that they round once. */
#define ROUNDED_ONCE(type, name, bits, emin) do { \
	type twice = (name)(number, 0), once; \
	if (!hex_once_item(&h, number, bits, emin) || memcmp(a[r->to], &twice, SIZE_OF(type))) break; \
	once = once_##name(number, 0); \
	memcpy(a[r->to], &once, SIZE_OF(type)); \
} while (0)
#define SIZE_OF(type) (sizeof(type) > 8 && LDBL_MANT_DIG == 64 ? 10 : sizeof(type))
static void round_once(void *const *a, const char *format, const char *input, const wchar_t *wide_format, const wchar_t *wide_input)
{
	static char other[ARGS + 1][SIZE], start[221], number[4096];
	static wchar_t wide_start[221];
	struct hex_once h;
	for (const struct real *r = reals; r < reals + real_count; r++) {
		void *o[ARGS + 1];
		int at = -1;
		for (int i = 0; i <= ARGS; i++) o[i] = other[i];
		memcpy(other[r->before], &at, sizeof at);
		if (wide_format) {
			wmemcpy(wide_start, wide_format, r->from), wcscpy(wide_start + r->from, L"%n");
			swscanf(wide_input, wide_start, o[0], o[1], o[2], o[3], o[4], o[5], o[6], o[7], o[8], o[9]);
		} else {
			memcpy(start, format, r->from), strcpy(start + r->from, "%n");
			sscanf(input, start, o[0], o[1], o[2], o[3], o[4], o[5], o[6], o[7], o[8], o[9]);
		}
		/* A conversion with a number of its argument may have left something else there. */
		memcpy(&at, other[r->before], sizeof at);
		if (at < 0 || (size_t)at > (wide_format ? wcslen(wide_input) : strlen(input))) continue;
		size_t n = 0, most = r->width && r->width < sizeof number - 1 ? r->width : sizeof number - 1;
		if (wide_format) for (const wchar_t *w = wide_input + at + wcsspn(wide_input + at, L" \t\n\v\f\r"); *w && n < most; w++) number[n++] = *w < 128 ? *w : '?';
		else for (const char *s = input + at + strspn(input + at, " \t\n\v\f\r"); *s && n < most; s++) number[n++] = *s;
		number[n] = 0;
		if (r->type == 0) ROUNDED_ONCE(float, strtof, FLT_MANT_DIG, FLT_MIN_EXP - FLT_MANT_DIG);
		if (r->type == 1) ROUNDED_ONCE(double, strtod, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG);
#if LDBL_MANT_DIG != 64
		if (r->type == 2) ROUNDED_ONCE(long double, strtold, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG);
#endif
	}
}
void fuzz_one(void)
{
	int how = byte() % 3;
	size_t n = strnlen((const char *)rest(), left());
	char *format = text(part(n), n);
	if (left()) byte();
	int bad = judge((const void *)format, how == 2);
	if (undefined("scanf-arguments", bad == ARGUMENTS) || undefined("scanf-allocation", bad == ALLOCATION)
		|| uncompared("scanf-width", bad == WIDTH) || uncompared("scanf-end", bad == END)) return;
	char *input = text(rest(), left());
	int hexadecimal = strstr(input, "0x") || strstr(input, "0X");
	void *a[ARGS];
	for (int i = 0; i < ARGS; i++) a[i] = room(SIZE);
	if (how == 2) {
		wchar_t *wf = wide((void *)format, n), *wi = wide(rest(), left());
		/* The bytes of a format above 0x7f make one character of two there, so it is judged again as text. */
		if (undefined("scanf-wide-bytes", !all_characters((void *)format, n) || strlen(format) != wcslen(wf))) return;
		CALL("swscanf", int, swscanf(wi, wf, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
		if (HEX_ONCE(hexadecimal && real_count)) round_once(a, 0, 0, wf, wi);
	} else if (how == 1) {
		FILE *f = fmemopen(input, strlen(input) + 1, "r");
		CALL("fscanf", int, fscanf(f, format, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
		put_int("position", ftell(f)), put_int("eof", !!feof(f)), put_int("error", !!ferror(f));
		fclose(f);
		if (HEX_ONCE(hexadecimal && real_count)) round_once(a, format, input, 0, 0);
	} else {
		CALL("sscanf", int, sscanf(input, format, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
		if (HEX_ONCE(hexadecimal && real_count)) round_once(a, format, input, 0, 0);
	}
	for (int i = 0; i < ARGS; i++) put("argument", a[i], SIZE);
}

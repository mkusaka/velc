/* One conversion between two texts. The harness builds the format, so that the
 * argument always has the type that the format names.
 * what, size, stars and 128 for swprintf, value (8 bytes), flags and digits up to 0, text before, 0, text behind */
#include <float.h>
#include <limits.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"-", "+", " ", "#", "0", "'", ".", ".0", "*", "20", "300", "1100", "2147483647", "2147483648", "99999999999", "\xc3\xa9", "%%", "%", "%y", "%h", 0};
const size_t fuzz_max = 300;
void fuzz_setup(void) { setlocale(LC_ALL, "C.UTF-8"); }

/* A number of the format that is neither small nor refused only costs time (1);
 * one near INT_MAX or above is refused (2), by swprintf only one above INT_MAX. */
static int costly(const char *s, int broad)
{
	int refused = 0;
	for (; *s; s++) {
		unsigned long v = 0;
		for (; *s >= '0' && *s <= '9'; s++) v = v < 1ul << 40 ? v * 10 + *s - '0' : v;
		if (v > 5000 && v < (broad ? 2147483648 : 2147483500)) return 1;
		if (v > 5000) refused = 2;
		if (!*s) break;
	}
	return refused;
}
/* Whether musl counts the digits behind the first one of a small number above INT_MAX. */
static int digits_wrap(const char *flags, const char *kind, long double value)
{
	const char *dot = strchr(flags, '.');
	char t[100], last = kind[strlen(kind) - 1] | 32;
	if (!dot || (last != 'e' && last != 'g') || value == 0 || value - value != 0) return 0;
	long precision = 0;
	for (dot++; *dot >= '0' && *dot <= '9'; dot++) if ((precision = precision * 10 + *dot - '0') > INT_MAX) return 0;
	snprintf(t, sizeof t, "%.60Le", value);
	return !*dot && precision - atoi(strchr(t, 'e') + 1) - (last == 'g') > INT_MAX;
}
#define TO(...) (broad ? swprintf(out, size, wide_at, ##__VA_ARGS__) : snprintf(out, size, text_at, ##__VA_ARGS__))
#define PRINT(value) (stars == 0 ? TO(value) : stars == 1 ? TO(x, value) : TO(x, y, value))
void fuzz_one(void)
{
	static const char *const kinds[] = {"d", "i", "u", "x", "X", "o", "hhd", "hhu", "hd", "hx", "c", "ld", "lu", "lx", "lld", "llo", "jd", "ju", "zu", "zx", "td",
		"f", "F", "e", "E", "g", "G", "a", "A", "Lf", "Le", "Lg", "La", "LA", "s", "ls", "S", "lc", "C", "p", "m", "lf", "n"};
	unsigned kind = byte() % (sizeof kinds / sizeof *kinds), size = byte(), stars = byte();
	int x = (signed char)byte() * 3, y = (signed char)byte();
	union { unsigned char b[16]; long i; double d; long double l; } v = {{0}};
	char format[400], flags[320], *f = format, *text_at;
	for (int i = 0; i < 8; i++) v.b[i] = byte();
	/* A long double is made of a double; its last bits come from the same bytes. */
	double d = v.d;
	long i = v.i;
	long double l = d;
	if (size & 1 && d == d && d - d == 0) l += (long double)d * i / 0x1p100L;
	size_t n = strnlen((const char *)rest(), left()), k = 0;
	const unsigned char *given = part(n);
	if (left()) byte();
	int broad = stars >> 7;
	stars = (stars & 127) % 3;
	for (size_t j = 0; j < n && k < 100; j++)
		if (strchr("-+ #0'123456789.", given[j])) flags[k++] = given[j];
	flags[k] = 0;
	/* Stars as width and precision, in the only places where they are allowed. */
	if (stars) {
		k = strspn(flags, "-+ #0'");
		strcpy(flags + k, stars == 1 ? "*" : "*.*");
	}
	if (undefined("printf-large", costly(flags, broad) == 1)) return;
	if (uncompared("printf-zero-wide", strchr("sScC", kinds[kind][strlen(kinds[kind]) - 1]) && kinds[kind][0] != 's' && strcmp(kinds[kind], "c") && strchr(flags, '0'))) return;
	if (uncompared("printf-wide-overflow", strchr("SC", kinds[kind][strlen(kinds[kind]) - 1]) ? costly(flags, broad) > 1 : kinds[kind][0] == 'l' && strchr("sc", kinds[kind][1]) && costly(flags, broad) > 1)) return;
	if (uncompared("printf-digits-wrap", digits_wrap(flags, kinds[kind], kinds[kind][0] == 'L' ? l : d))) return;
	n = strnlen((const char *)rest(), left());
	for (const unsigned char *p = part(n); n--; p++) if (*p != '%') *f++ = *p;
	if (left()) byte();
	*f++ = '%', strcpy(f, flags), f += strlen(f), strcpy(f, kinds[kind]), f += strlen(f);
	n = left() < 60 ? left() : 60;
	for (const unsigned char *p = rest(); n-- && *p; p++) if (*p != '%') *f++ = *p;
	*f = 0;
	/* In a wide format a byte above 127 makes one character with the byte behind it. */
	wchar_t *wide_at = broad ? wide((unsigned char *)format, f - format) : 0;
	/* %p is the first thing in the format, and not the last. */
	if (uncompared("printf-wide-refused", broad && *kinds[kind] == 'p' && *wide_at == '%' && wide_at[strlen(flags) + 2])) return;
	text_at = broad ? 0 : text(format, f - format);
	size_t bytes = broad ? size * sizeof(wchar_t) : size;
	void *out = room(bytes);
	int r;
	const char *c = kinds[kind];
	errno = 7777;
	if (strchr("sS", c[strlen(c) - 1])) {
		/* The text is what the input has left, without a 0 if a precision bounds it. */
		size_t length = left() < 100 ? left() : 100;
		if (*c == 's') r = PRINT(text(rest(), length)); else r = PRINT(wide(rest(), length));
	} else if (*c == 'n') { int *to = room(sizeof *to); r = PRINT(to); put("n", to, sizeof *to); }
	else if (*c == 'p') r = PRINT((void *)i);
	else if (*c == 'm') { errno = i & 127; r = stars == 0 ? TO() : stars == 1 ? TO(x) : TO(x, y); }
	else if (*c == 'L') r = PRINT(l);
	else if (strchr("fFeEgGaA", c[strlen(c) - 1])) r = PRINT(d);
	else if (!strcmp(c, "lc") || *c == 'C') r = PRINT((wint_t)(i & 0x1fffff));
	else if (*c == 'l' || *c == 'j' || *c == 'z' || *c == 't') r = PRINT(i);
	else r = PRINT((int)i);
	int error = errno;
	put_int("result", r), put_int("errno", error), put("output", out, bytes);
}

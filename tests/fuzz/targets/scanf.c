/* wide?, format, 0, input. Every argument is a pointer to memory that holds any result. */
#include <limits.h>
#include <locale.h>
#include <stdio.h>
#include <wchar.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"%d", "%i", "%u", "%x", "%o", "%hhd", "%hd", "%ld", "%lld", "%jd", "%zu", "%td", "%f", "%lf", "%Lf", "%a", "%s", "%5s", "%ls", "%S", "%c", "%3c", "%lc", "%[a-z]", "%[^]]", "%[]-a]", "%l[^,]",
	"%*d", "%*s", "%2$d", "%1$s", "%n", "%hhn", "%p", "%%", " ", "0x", "0x1p3", "nan(", "infinity", "1e", "-", "+", "\xc3\xa9", "99999999999999999999", 0};
const size_t fuzz_max = 220;
void fuzz_setup(void) { setlocale(LC_ALL, "C.UTF-8"); }

enum { ARGS = 9, SIZE = 1040 };
static int digit(int c) { return c >= '0' && c <= '9'; }
enum { FINE, ARGUMENTS, ALLOCATION, WIDTH, END };
/* Reads a format as musl does, up to the first conversion that it refuses. The worst thing decides:
 * nobody may run a format that asks for more pointers, whatever else is wrong with it. */
static int judge(const unsigned char *p, int is_wide)
{
	int next = 0, allocation = 0, wide_field = 0;
	for (; *p; p++) {
		if (*p != '%') continue;
		if (*++p == '%') continue;
		int stores = *p != '*';
		if (!stores) p++;
		else if (digit(*p) && p[1] == '$') {
			/* The number counts from the next argument, not from the first one. */
			if (*p == '0' || next + (*p - '0') > ARGS) return ARGUMENTS;
			p += 2;
		} else if (++next > ARGS) return ARGUMENTS;
		unsigned long width = 0;
		for (; digit(*p); p++) if ((width = width * 10 + *p - '0') > INT_MAX) wide_field = 1, width = INT_MAX;
		if (*p == 'm') allocation |= stores, p++;
		int length = *p && strchr("hljztL", *p);
		if (length) {
			p++;
			if ((p[-1] == 'h' || p[-1] == 'l') && *p == p[-1]) p++;
		}
		if (!*p || !strchr("diouxaefgAEFGXsc[SCpn", *p)) {
			/* The narrow functions take any character behind a length, also the end. */
			if (is_wide || !length) break;
			if (!*p) return allocation ? ALLOCATION : wide_field ? WIDTH : END;
		}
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
	void *a[ARGS];
	for (int i = 0; i < ARGS; i++) a[i] = room(SIZE);
	if (how == 2) {
		wchar_t *wf = wide((void *)format, n), *wi = wide(rest(), left());
		/* The bytes of a format above 0x7f make one character of two there, so it is judged again as text. */
		if (undefined("scanf-wide-bytes", !all_characters((void *)format, n) || strlen(format) != wcslen(wf))) return;
		CALL("swscanf", int, swscanf(wi, wf, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
	} else if (how == 1) {
		FILE *f = fmemopen(input, strlen(input) + 1, "r");
		CALL("fscanf", int, fscanf(f, format, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
		put_int("position", ftell(f)), put_int("eof", !!feof(f)), put_int("error", !!ferror(f));
		fclose(f);
	} else CALL("sscanf", int, sscanf(input, format, a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]));
	for (int i = 0; i < ARGS; i++) put("argument", a[i], SIZE);
}

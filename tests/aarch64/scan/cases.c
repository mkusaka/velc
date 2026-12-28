/* Random calls of the scanf family. A case is one source and up to three
 * scans of it. Its line has every result and a hash of all output memory,
 * guard bytes included; a stream is then read to its end. The linker wraps
 * the allocator, so sizes, failures and leaks are compared too.
 * usage: cases FIRST COUNT DIRECTORY substitute|exact [verbose] */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <fenv.h>
#include <limits.h>
#include <locale.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>
#define HEX_ONCE(changed) 0
#define HEX_RANGE(silent) 0
#define HEX_TINY(underflow) 0
#define DEC_TINY(underflow) 0
#include "../../strtod/hex-once.h"

static uint64_t state;
static unsigned rnd(unsigned n)
{
	state = state * 6364136223846793005ull + 1442695040888963407ull;
	return (unsigned)(state >> 33) % n;
}
#define PICK(a) (a)[rnd(sizeof(a) / sizeof *(a))]

static char out[1 << 20];
static size_t used;
static int verbose, substitute;
#define SAY(...) (used += snprintf(out + used, sizeof out - used, __VA_ARGS__))
static void flush(void)
{
	for (size_t i = 0; i < used;) {
		ssize_t n = write(1, out + i, used - i);
		if (n <= 0) _exit(99);
		i += n;
	}
	used = 0;
}
static uint64_t mix(uint64_t h, const void *p, size_t n)
{
	const unsigned char *s = p;
	uint64_t w;
	for (; n >= 8; n -= 8, s += 8) memcpy(&w, s, 8), h = (h ^ w) * 0x9e3779b97f4a7c15ull, h ^= h >> 29;
	while (n--) h = (h ^ *s++) * 0x100000001b3ull;
	return h;
}
static void dump(const char *name, const void *p, size_t n)
{
	const unsigned char *s = p;
	if (!verbose) return;
	SAY("  %s %zu:", name, n);
	for (size_t i = 0; i < n && i < 400; i++)
		if (s[i] > 32 && s[i] < 127 && s[i] != '\\') SAY("%c", s[i]);
		else SAY("\\%02x", s[i]);
	SAY("\n");
}

/* Allocations during a scan: a hash of the sizes and the number of live ones.
 * Request number `refuse` fails. */
static int watch, live, requests, refuse;
static uint64_t sizes;
void *__real_malloc(size_t), *__real_realloc(void *, size_t);
void __real_free(void *);
static int refused(size_t n)
{
	if (!watch) return 0;
	sizes = mix(sizes, &n, sizeof n);
	if (++requests != refuse && n < 1 << 28) return 0;
	errno = ENOMEM;
	return 1;
}
void *__wrap_malloc(size_t n)
{
	if (refused(n)) return 0;
	live += watch;
	return __real_malloc(n);
}
void *__wrap_realloc(void *p, size_t n)
{
	if (refused(n)) return 0;
	live += watch && !p;
	return __real_realloc(p, n);
}
void __wrap_free(void *p)
{
	live -= watch && p;
	__real_free(p);
}

enum { MOST = 200000, SLOTS = 16 };
static unsigned char input[MOST + 64];
static size_t length;
static int wide, utf;
static int fmt[600];
static int flen;

static void byte(int c) { if (length < MOST) input[length++] = c; }
static void text(const char *s) { while (*s) byte((unsigned char)*s++); }
/* A character of the locale, or a byte that is none. */
static void encode(unsigned c)
{
	if (c < 128 || !utf) byte(c);
	else if (c < 0x800) byte(0xc0 | c >> 6), byte(0x80 | c & 63);
	else if (c < 0x10000) byte(0xe0 | c >> 12), byte(0x80 | c >> 6 & 63), byte(0x80 | c & 63);
	else byte(0xf0 | c >> 18), byte(0x80 | c >> 12 & 63), byte(0x80 | c >> 6 & 63), byte(0x80 | c & 63);
}
static const unsigned chars[] = {0xe9, 0x3042, 0x1f600, 0x7ff, 0x800, 0x85, 0x2003, 0x3000, 0xa0, 0x10ffff};
static void put(int c) { if (flen < 590) fmt[flen++] = c; }
static void puts_format(const char *s) { while (*s) put((unsigned char)*s++); }
static void put_char(unsigned c)
{
	size_t at = length;
	if (wide) { put(c); return; }
	encode(c);
	for (size_t i = at; i < length; i++) put(input[i]);
	length = at;
}

static void blanks(void) { for (int n = rnd(3) ? rnd(2) : rnd(5); n--;) byte(" \t\n\v\f\r"[rnd(6)]); }
static int letter(void) { return rnd(4) ? "abcxyzmn"[rnd(8)] : 33 + rnd(94); }
static void word(void)
{
	int n = rnd(12) ? rnd(9) : rnd(150);
	while (n--)
		switch (rnd(24)) {
		case 0: byte(128 + rnd(128)); break;
		case 1: byte(rnd(3) ? 32 : 0); break;
		case 2: case 3: case 4: encode(PICK(chars)); break;
		case 5: { size_t at = length; encode(PICK(chars)); if (length > at + 1) length -= 1 + rnd(length - at - 1); break; }
		case 6: byte("-]^%[ "[rnd(6)]); break;
		default: byte(letter());
		}
}
static void digits(int n, int base) { while (n--) byte("0123456789abcdefABCDEF"[rnd(base == 16 ? 22 : base)]); }
static void integer(void)
{
	static const char *const some[] = {"0x", "0X", "0x1f", "0xg", "0xx", "-0x", "+0X7", "0", "-0", "00", "08", "0b1", "+", "-", "+-1",
		"18446744073709551615", "18446744073709551616", "-18446744073709551615", "-18446744073709551616", "4294967295",
		"4294967296", "-2147483649", "9223372036854775808", "-9223372036854775809", "0xffffffffffffffff", "0x10000000000000000",
		"01777777777777777777777", "02000000000000000000000", "99999999999999999999999999", "42949672959", "1_", "12abc", "0x0", "0x00000000000000000000001"};
	if (rnd(3)) { text(PICK(some)); return; }
	if (!rnd(3)) byte("+-"[rnd(2)]);
	int base = (int[]){8, 10, 10, 16}[rnd(4)];
	if (base == 16 && rnd(2)) text("0x");
	digits(rnd(8) ? 1 + rnd(12) : rnd(40), base);
}
/* Exactly between two values of `bits` bits, or one digit beside that: an odd
 * integer times a power of two, down to the subnormal numbers. */
static void halfway(int bits, int least)
{
	static uint32_t limb[1800];
	int n = 1, e = (int[]){(int)rnd(200) - 160, -(int)rnd(least + 1), (int)rnd(40) - least}[rnd(3)], width = rnd(4) ? bits + 1 : 2 + rnd(bits);
	limb[0] = 1;
	for (int i = 1 - width; i < abs(e); i++) {
		/* The leading one, random bits, a final one, then fives or twos. */
		uint32_t factor = i < 0 || e > 0 ? 2 : 5, carry = i < 0 && (i == -1 || rnd(2));
		for (int k = 0; k < n; k++) {
			uint64_t v = (uint64_t)limb[k] * factor + carry;
			limb[k] = v % 1000000000;
			carry = v / 1000000000;
		}
		if (carry) limb[n++] = carry;
	}
	char s[16];
	snprintf(s, sizeof s, "%u", limb[n - 1]);
	text(s);
	for (int k = n - 1; k--;) snprintf(s, sizeof s, "%09u", limb[k]), text(s);
	switch (rnd(4)) {
	case 0: if (input[length - 1] != '9') input[length - 1]++; break;
	case 1: if (input[length - 1] != '0') input[length - 1]--; break;
	case 2: byte('.'); for (int k = rnd(900); k--;) byte('0'); byte('1'); break;
	}
	if (e < 0) snprintf(s, sizeof s, "e%d", e), text(s);
}
static void real(void)
{
	if (!rnd(120)) { if (rnd(3)) halfway(53, 1075); else halfway(24, 150); return; }
	if (!rnd(120)) { halfway(113, 1000); return; }
	static const char *const some[] = {"inf", "INF", "-inf", "infinity", "-InFiNiTy", "infin", "infinite", "in", "i", "infx", "nan", "-nan", "NAN(",
		"nan()", "nan(12_aZ)", "nan(12", "nan(1 2)", "nan(-)", "na", "n", "nanx", ".", "..", "+.", ".e1", "e1", "5.", ".5", "-.5e1", "0.", "0..",
		"1..2", "1.2.3", "1e", "1e+", "1e-", "1ex", "1e+x", "1e5", "1E-5", "1e5.5", "0x", "0x.", "0x.p1", "0x1p", "0x1p+", "0x1.8p3", "0X.8P-1", "0xp1",
		"0x1.p1", "-0x0p5", "0e", "0e5", "00.00e1", "1e400", "-1e400", "1e-400", "1e-46", "1e39", "1e5000", "1e-5000", "0x1p-1074", "0x1p-1075", "0x1p-150",
		"0x1p99999999999999999999", "1e99999999999999999999", "1e-99999999999999999999", "0e99999999999999999999", "3.4028235677973366e38",
		"1.7976931348623159e308", "4.9406564584124654e-324", "2.4703282292062327e-324", "2.4703282292062328e-324", "16777217", "9007199254740993",
		"0x1.000001p0", "0x1.00000100000000000001p0", "0x1.fffffffffffff8p1023", "6.4751751194380251109244389582276465525e-4966"};
	if (rnd(2)) { text(PICK(some)); return; }
	if (!rnd(3)) byte("+-"[rnd(2)]);
	int hex = !rnd(3);
	if (hex) text("0x");
	digits(rnd(6) ? rnd(6) : rnd(60), hex ? 16 : 10);
	if (rnd(3)) byte('.'), digits(rnd(6) ? rnd(8) : rnd(60), hex ? 16 : 10);
	if (rnd(2)) {
		byte(hex ? "pP"[rnd(2)] : "eE"[rnd(2)]);
		if (rnd(2)) byte("+-"[rnd(2)]);
		digits(rnd(5), 10);
	}
}
/* An item far longer than any buffer; its scale often cancels its zeros. */
static void giant(void)
{
	int hex = !rnd(3), n = 60000 + rnd(80000), form = rnd(5);
	if (!rnd(3)) { halfway(113, 16495); return; }
	if (hex) text("0x");
	if (form == 0) { for (int i = 0; i < n; i++) byte('0'); digits(9, 10); }
	if (form == 1) { text("0."); for (int i = 0; i < n; i++) byte('0'); digits(1 + rnd(9), 10); }
	if (form == 2) digits(n, hex ? 16 : 10);
	if (form == 3) { byte('1'); for (int i = 0; i < n; i++) byte('0'); if (rnd(2)) byte('1'); }
	if (form == 4) {
		/* A halfway case whose last digit decides. */
		text(hex ? "1.00000100000000000000000000000" : rnd(2) ? "9007199254740993." : "10384593717069655257060992658440193.");
		for (int i = 0; i < n; i++) byte('0');
		if (rnd(2)) byte('1');
	}
	char e[40];
	snprintf(e, sizeof e, "%c%d", hex ? 'p' : 'e', (form == 1 ? 1 : form == 2 || form == 3 ? -1 : 0) * n * (hex ? 4 : 1) + (int)rnd(20) - 10);
	if (rnd(6)) text(e);
}

static void number(int n) { char s[24]; snprintf(s, sizeof s, "%d", n); puts_format(s); }
static void set(void)
{
	static const char *const some[] = {"[a-z]", "[^a-z]", "[]abc]", "[^]]", "[^]a-c]", "[-a]", "[a-]", "[^-]", "[z-a]", "[a-c-z]", "[--/a]", "[^-a-m]", "[]-a]",
		"[0-9.]", "[abc", "[", "[^", "[]", "[^]", "[a-", "[ab-", "[a-z-9]", "[^\n]", "[^ \t]", "[%d]", "[]]", "[-]", "[!-~]", "[a-a]", "[a--]"};
	if (rnd(3)) { puts_format(PICK(some)); return; }
	put('[');
	if (rnd(3) == 0) put('^');
	for (int n = 1 + rnd(6); n--;)
		switch (rnd(8)) {
		case 0: case 1: put('-'); break;
		case 2: put_char(PICK(chars)); break;
		case 3: if (wide) put(0x3000 + rnd(256)); else put(128 + rnd(128)); break;
		default: put(letter());
		}
	if (rnd(20)) put(']');
}

/* One directive and usually input that suits it. */
static void directive(void)
{
	static const char codes[] = "diouxXpnscCS[[aefgAEFGssc[dff";
	static const char *const lengths[] = {"hh", "h", "l", "l", "ll", "j", "z", "t", "L", "L"};
	if (!rnd(4)) { for (int n = 1 + rnd(2); n--;) put(" \t\n"[rnd(3)]); blanks(); }
	if (!rnd(6)) {
		if (!rnd(3)) puts_format("%%"), blanks(), byte('%');
		else if (rnd(3)) { int c = letter(); put(c); if (c == '%') put(c); byte(c); }
		else { unsigned c = PICK(chars); put_char(c); encode(c); }
		if (!rnd(8)) length--;
		return;
	}
	put('%');
	if (!rnd(6)) put('*');
	else if (!rnd(5)) put('0' + rnd(10)), put('$');
	if (!rnd(3)) number(rnd(4) ? 1 + rnd(6) : rnd(30) ? rnd(40) : INT_MAX - rnd(2));
	if (!rnd(6)) put('m');
	int code = codes[rnd(sizeof codes - 1)];
	if (!rnd(60)) code = 33 + rnd(94);
	int real_code = strchr("aefgAEFG", code) != 0;
	if (real_code ? rnd(3) : !rnd(3)) puts_format(real_code && rnd(6) ? rnd(2) ? "l" : "L" : PICK(lengths));
	if (code == '[') set();
	else put(code);
	if (!strchr("cC[n", code) || !rnd(5)) blanks();
	if (!rnd(9)) return;
	if (code == 'n') return;
	if (strchr("diouxXp", code)) integer();
	else if (real_code) real();
	else word();
	if (rnd(2)) byte(' ');
}

/* What the format does with the arguments, by the rules of musl, to know the
 * slots that receive storage and to refuse what is undefined there. */
enum { FINE, TRUNCATED, WIDTH, MANY, SHARED, NARROW_CHAR, REASONS };
static const char *const reasons[] = {"", "format ends after a length modifier: musl reads past it", "width above INT_MAX: signed overflow in musl",
	"more than 16 arguments", "storage slot used twice: the test could not free it",
	"%mc of one or two wide characters as bytes: musl writes past its storage"};
struct slot { int uses, storage, wide, chars; } slots[SLOTS];
static int digit(int c) { return c >= '0' && c <= '9'; }
static int plan(void)
{
	int next = 0;
	memset(slots, 0, sizeof slots);
	fmt[flen] = fmt[flen + 1] = fmt[flen + 2] = 0;
	for (int *p = fmt; *p; p++) {
		if (*p != '%') continue;
		if (*++p == '%') continue;
		int slot = -1, storage = 0, length = 0, longer = 0;
		if (*p == '*') p++;
		else if (digit(*p) && p[1] == '$') slot = next + (*p == '0' ? 0 : *p - '1'), p += 2;
		else slot = next++;
		if (slot >= SLOTS) return MANY;
		long long width = 0;
		for (; digit(*p); p++) if ((width = 10 * width + *p - '0') > INT_MAX) return WIDTH;
		if (*p == 'm') storage = 1, p++;
		if (*p && strchr("hljztL", *p) && *p < 128) {
			length = 1;
			longer = *p == 'z' || *p == 't' || (*p == 'l' && p[1] != 'l');
			p += (*p == 'h' || *p == 'l') && p[1] == *p ? 2 : 1;
		}
		int c = *p;
		if (!c) return length ? TRUNCATED : FINE;
		if (c == 'S' || c == 'C') c |= 32, longer = 1;
		else if (!length && (c > 127 || !strchr("diouxXpnsc[aefgAEFG", c))) return FINE;
		if (slot >= 0) {
			struct slot *s = slots + slot;
			storage = storage && (c == 's' || c == 'c' || c == '[');
			if (s->uses++ && (storage || s->storage)) return SHARED;
			if (storage) *s = (struct slot){1, 1, longer, c == 'c' ? width ? width : 1 : 0};
			if (storage && wide && utf && !longer && c == 'c' && width < 3) return NARROW_CHAR;
		}
		if (c == '[') {
			if (*++p == '^') p++;
			if (*p) p++;
			while (*p && *p != ']') p++;
			if (!*p) return FINE;
		}
	}
	return FINE;
}
static unsigned excluded[REASONS];
static void format(void)
{
	for (;;) {
		size_t start = length;
		flen = 0;
		for (int n = rnd(12) ? 1 + rnd(5) : 0; n--;) directive();
		if (!rnd(8) && flen)
			switch (rnd(3)) {
			case 0: fmt[rnd(flen)] = 33 + rnd(94); break;
			case 1: flen = rnd(flen); break;
			case 2: { int i = rnd(flen); memmove(fmt + i, fmt + i + 1, (--flen - i) * sizeof *fmt); break; }
			}
		int why = plan();
		if (!why) return;
		excluded[why]++;
		length = start;
	}
}
static void damage(void)
{
	if (length)
		switch (rnd(12)) {
		case 0: length = rnd(length); break;
		case 1: input[rnd(length)] = rnd(256); break;
		case 2: input[rnd(length)] = "0x.e- \n%"[rnd(8)]; break;
		case 3: { size_t i = rnd(length); memmove(input + i, input + i + 1, --length - i); break; }
		}
}

static unsigned char memory[SLOTS * (4 * (size_t)MOST + 256)] __attribute__((aligned(16)));
static size_t extent;
static void *args[SLOTS];
static const char *const shapes[] = {"sscanf", "swscanf", "file", "pipe", "cookie", "memory"};
enum { STRING, WSTRING, FILE_KIND, PIPE, COOKIE, MEMORY, KINDS };

/* A cookie gives its data in pieces, with errors and ends between them. */
static size_t cookie_at;
static unsigned cookie_seed;
static uint64_t cookie_log;
static ssize_t cookie_read(void *c, char *p, size_t n)
{
	cookie_seed = cookie_seed * 1103515245 + 12345;
	unsigned how = cookie_seed >> 16 & 15, some = cookie_seed >> 20 & 7;
	ssize_t r = n < length - cookie_at ? n : length - cookie_at;
	if (how == 0) r = -1, errno = EIO;
	else if (how == 1) r = 0;
	else if (how < 8 && r > 1 + some) r = 1 + some;
	if (r > 0) memcpy(p, input + cookie_at, r), cookie_at += r;
	size_t note[2] = {n, r};
	cookie_log = mix(cookie_log, note, sizeof note);
	return r;
}

#define A(i) args[i]
#define ARGS A(0), A(1), A(2), A(3), A(4), A(5), A(6), A(7), A(8), A(9), A(10), A(11), A(12), A(13), A(14), A(15)
static wchar_t wide_input[MOST + 1];
static void decode_input(void)
{
	size_t n = 0;
	for (size_t i = 0; i < length;) {
		unsigned c = input[i++];
		int more = !utf || c < 0xc2 ? 0 : c < 0xe0 ? 1 : c < 0xf0 ? 2 : c < 0xf5 ? 3 : 0;
		if (c >= 128 && !more) c |= 0xdf00;
		else if (more) {
			unsigned v = c & 63 >> more, k = 0;
			while (k < more && i + k < length && input[i + k] >> 6 == 2) v = v << 6 | input[i + k++] & 63;
			if (k == more && v < 0x110000) c = v, i += k;
			else c = 0xdf00 | c;
		}
		if (!rnd(400)) c = (unsigned[]){0x110000, 0xd800, 0x3042, -2}[rnd(4)];
		wide_input[n++] = c;
	}
	wide_input[n] = 0;
}

static void scan(FILE *f, int kind)
{
	static char narrow[600];
	static wchar_t broad[600];
	for (int i = 0; i <= flen; i++) narrow[i] = fmt[i], broad[i] = fmt[i];
	memset(memory, 0xa7, extent * SLOTS);
	for (int i = 0; i < SLOTS; i++) args[i] = rnd(40) || slots[i].storage && rnd(4) ? memory + extent * i + 64 : 0;
	dump("format", narrow, flen);
	if (wide && verbose) { SAY("  wide format:"); for (int i = 0; i < flen; i++) SAY(" %x", fmt[i]); SAY("\n"); }
	refuse = rnd(8) ? 0 : 1 + rnd(3);
	live = requests = 0;
	sizes = 0;
	int r, start = rnd(5) ? 77 : 0;
	feclearexcept(FE_ALL_EXCEPT);
	watch = 1;
	errno = start;
	switch (kind) {
	case STRING: r = sscanf((char *)input, narrow, ARGS); break;
	case WSTRING: r = swscanf(wide_input, broad, ARGS); break;
	default: if (f == stdin) r = wide ? wscanf(broad, ARGS) : scanf(narrow, ARGS);
		else r = wide ? fwscanf(f, broad, ARGS) : fscanf(f, narrow, ARGS);
	}
	int e = errno;
	int raised = fetestexcept(FE_ALL_EXCEPT);
	watch = 0;
	uint64_t h = 0;
	for (int i = 0; i < SLOTS; i++) {
		static const unsigned char none[8] = {0xa7, 0xa7, 0xa7, 0xa7, 0xa7, 0xa7, 0xa7, 0xa7};
		unsigned char *p = memory + extent * i + 64;
		struct slot *s = slots + i;
		if (args[i] && s->storage && memcmp(p, none, 8)) {
			void *q;
			memcpy(&q, p, 8);
			size_t n = !s->chars ? s->wide ? 4 * wcslen(q) + 4 : strlen(q) + 1 : wide && !s->wide ? 1 : s->chars * (size_t)(s->wide && wide ? 4 : 1);
			if (s->chars && s->wide && !wide) n = 4;
			dump("storage", q, n);
			h = mix(h + n, q, n);
			memset(p, 0x55, 8);
			free(q);
			live--;
		}
		if (verbose)
			for (size_t k = extent, a = 0; k--;)
				if (memory[extent * i + k] != 0xa7) {
					while (memory[extent * i + a] == 0xa7) a++;
					char name[40];
					snprintf(name, sizeof name, "slot %d at %d", i, (int)a - 64);
					dump(name, memory + extent * i + a, k + 1 - a);
					break;
				}
	}
	h = mix(h, memory, extent * SLOTS);
	SAY(" %d,%d,%x,%llx,%d", r, e, raised, (unsigned long long)h, live);
	if (requests) SAY(",m%d,%llx", requests, (unsigned long long)sizes & 0xffff);
	if (verbose) SAY("\n");
}

/* Whether musl rounds a hexadecimal number of the input wrongly (M27). */
static int rounds_wrongly(void)
{
	struct hex_once h;
	const char *s = (const char *)input;
	for (size_t i = 0; i + 1 < length; i++)
		if (s[i] == '0' && (s[i + 1] | 32) == 'x' && (hex_once(&h, s + i, LDBL_MANT_DIG, LDBL_MIN_EXP - LDBL_MANT_DIG)
			|| hex_once(&h, s + i, DBL_MANT_DIG, DBL_MIN_EXP - DBL_MANT_DIG))) return 1;
	return 0;
}

static void one(unsigned long long n, const char *dir)
{
	char path[300];
	int kind, pair[2] = {-1, -1};
	static char own[2048];
	state = n * 0x9e3779b97f4a7c15ull ^ n >> 7;
	for (int i = 0; i < 4; i++) rnd(2);
	kind = rnd(KINDS);
	wide = kind == WSTRING || kind > WSTRING && kind != MEMORY && rnd(2);
	utf = rnd(3) != 0;
	setlocale(LC_CTYPE, utf ? "C.UTF-8" : "C");
	length = 0;
	SAY("%llu %s%s%s", n, wide ? "w-" : "", utf ? "u-" : "", shapes[kind]);
	int scans = kind < FILE_KIND ? 1 : 1 + rnd(3);
	static int formats[3][600], lengths[3];
	static struct slot plans[3][SLOTS];
	for (int i = 0; i < scans; i++) {
		if (!i && !rnd(1500)) {
			/* The later formats see what is left of the item. */
			static const char *const some[] = {"%f", "%lf", "%Lf", "%*e%n", "%La%n", "%60000lg%n", "%Lf%n%d", "%d", "%ms", "%m[0-9.]", "%*s%n", "%Lf%*s%n"};
			flen = 0;
			puts_format(PICK(some));
			if (kind == PIPE) kind = FILE_KIND;
			giant();
			plan();
		} else format();
		memcpy(formats[i], fmt, sizeof fmt);
		memcpy(plans[i], slots, sizeof slots);
		lengths[i] = flen;
	}
	if (rnd(2)) damage();
	input[length] = 0;
	if (rounds_wrongly()) SAY(" M27");
	extent = (4 * length + 143) / 16 * 16 + 64;
	dump("input", input, length);
	FILE *f = 0;
	snprintf(path, sizeof path, "%s/data", dir);
	if (kind == WSTRING) decode_input();
	if (kind == FILE_KIND) {
		int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
		if (write(fd, input, length) != length) _exit(98);
		close(fd);
		if (!rnd(400)) {
			/* The entries for standard input, in a process of their own. */
			flush();
			pid_t child = fork();
			if (child) { waitpid(child, 0, 0); return; }
			dup2(open(path, O_RDONLY), 0);
			f = stdin;
		} else f = fopen(path, rnd(30) ? rnd(2) ? "r" : "r+" : "a");
	}
	if (kind == PIPE) {
		if (pipe(pair) || write(pair[1], input, length) != length) _exit(97);
		close(pair[1]);
		f = fdopen(pair[0], "r");
	}
	if (kind == COOKIE) {
		cookie_at = 0;
		cookie_seed = rnd(1u << 31);
		cookie_log = 0;
		f = fopencookie(0, "r", (cookie_io_functions_t){cookie_read});
	}
	if (kind == MEMORY) f = fmemopen(input, length + 1, "r");
	if (kind >= FILE_KIND) {
		if (!f) _exit(96);
		static const int room[] = {0, 1, 1, 2, 3, 4, 7, 16, 100, 1016};
		int size = PICK(room);
		/* musl returns an ASCII character to a wide stream by moving its
		 * cursor only. Without a buffer the character never was there, so
		 * the next read gives whatever the reserve held. A buffer of one
		 * byte makes the same reads and holds it. */
		if (!size && wide && substitute) size = 1;
		if (rnd(3)) setvbuf(f, own, size ? _IOFBF : _IONBF, size + 8);
		for (int i = rnd(5) ? 0 : rnd(4); i--;)
			switch (rnd(4)) {
			case 0: case 1: SAY(" %d", wide ? (int)getwc(f) : getc(f)); break;
			case 2: SAY(" %d", ungetc('0' + rnd(10), f)); break;
			case 3: fwide(f, (int)rnd(3) - 1); break;
			}
		if (verbose) SAY("\n");
	}
	for (int i = 0; i < scans; i++) {
		memcpy(fmt, formats[i], sizeof fmt);
		memcpy(slots, plans[i], sizeof slots);
		flen = lengths[i];
		scan(f, kind);
		if (f) {
			SAY(";%d%d%d", !!feof(f), !!ferror(f), fwide(f, 0));
			if (kind == FILE_KIND || kind == MEMORY) SAY("@%lld", (long long)ftello(f));
		}
	}
	if (f) {
		uint64_t h = 0;
		int c, again = kind == COOKIE ? 40 : 1;
		size_t rest = 0;
		do {
			clearerr(f);
			while ((c = getc(f)) >= 0) {
				unsigned char b = c;
				h = mix(h, &b, 1);
				if (rest++ < 60 && verbose) SAY("%02x ", c);
			}
		} while (--again);
		SAY(" rest %zu %llx", rest, (unsigned long long)h);
		if (kind == COOKIE) SAY(" log %llx", (unsigned long long)cookie_log);
		if (f == stdin) { SAY(" stdin\n"); flush(); _exit(0); }
		fclose(f);
	}
	SAY("\n");
}

int main(int argc, char **argv)
{
	unsigned long long first = strtoull(argv[1], 0, 0), count = strtoull(argv[2], 0, 0);
	substitute = !strcmp(argv[4], "substitute");
	verbose = argc > 5;
	for (unsigned long long n = first; n < first + count; n++) {
		one(n, argv[3]);
		if (used > sizeof out / 2 || verbose) flush();
	}
	for (int i = 1; i < REASONS; i++) SAY("excluded %u %s\n", excluded[i], reasons[i]);
	flush();
	return 0;
}

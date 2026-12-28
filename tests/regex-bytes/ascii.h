/* A search with characters of more than one byte, and the same search with one byte for each.
 *
 * With back references musl counts wrong offsets beside such characters (M98), so it cannot
 * judge a library there. It can judge the search in which each of them is replaced everywhere,
 * in the expression and in the subject, by an ASCII character that is in neither. The new one
 * has to be one of a word if the old one is, to have the same case rules under REG_ICASE, and
 * to be treated in the same way by each bracket and class of the expression, which is tried
 * with the library, one character at a time and without a back reference. */
#ifndef ASCII_H
#define ASCII_H
#include <regex.h>
#include <string.h>
#include <wchar.h>
#include <wctype.h>

enum { ASCII_MAX = 1024, ASCII_KINDS = 40 };
struct ascii {
	char pattern[ASCII_MAX], subject[ASCII_MAX];
	int at[ASCII_MAX];      /* where each byte of the new subject was in the old one */
};

/* The bytes of the character at s, or 0 if there is none. */
static int ascii_read(const char *text, wchar_t *c)
{
	const unsigned char *s = (const unsigned char *)text;
	int n = *s < 0x80 ? 1 : *s < 0xc2 ? 0 : *s < 0xe0 ? 2 : *s < 0xf0 ? 3 : *s < 0xf5 ? 4 : 0;
	*c = n == 1 ? *s : *s & (0x7f >> n);
	for (int i = 1; i < n; i++) {
		if ((s[i] & 0xc0) != 0x80) return 0;
		*c = *c << 6 | (s[i] & 0x3f);
	}
	if (n == 3 && (*c < 0x800 || (*c >= 0xd800 && *c < 0xe000))) return 0;
	return n == 4 && (*c < 0x10000 || *c > 0x10ffff) ? 0 : n;
}
static int ascii_write(char *to, wchar_t c)
{
	if (c < 0x80) return *to = c, 1;
	int n = c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
	for (int i = n; --i; c >>= 6) to[i] = 0x80 | (c & 0x3f);
	*to = (0xf00 >> n) | c;
	return n;
}

/* The length of the atom at p if it stands for a set of characters, or 0. */
static int ascii_set(const wchar_t *p)
{
	if (*p == '\\') return p[1] && wcschr(L"wWsSdD", p[1]) ? 2 : 0;
	if (*p != '[') return 0;
	int i = 1 + (p[1] == '^');
	if (p[i] == ']') i++;
	for (; p[i] && p[i] != ']'; i++) {
		wchar_t kind = p[i + 1];
		if (p[i] != '[' || (kind != ':' && kind != '.' && kind != '=')) continue;
		for (i += 2; p[i] && !(p[i] == kind && p[i + 1] == ']'); i++);
		if (!p[i]) return 0;
		i++;
	}
	return p[i] ? i + 1 : 0;
}
/* Whether the set takes c, or an error. */
static int ascii_takes(const wchar_t *set, int n, wchar_t from, wchar_t to, const wchar_t *c, int count, int cflags, int *result)
{
	char text[4 * ASCII_MAX + 1], *end = text, one[5];
	regex_t re;
	for (int i = 0; i < n; i++) end += ascii_write(end, set[i] == from ? to : set[i]);
	*end = 0;
	int status = regcomp(&re, text, cflags | REG_NOSUB);
	if (status) return status;
	for (int i = 0; i < count; i++) {
		one[ascii_write(one, c[i] == from ? to : c[i])] = 0;
		result[i] = regexec(&re, one, 0, 0, 0);
	}
	regfree(&re);
	return 0;
}
static int ascii_equal(wchar_t a, wchar_t b)
{
	return a == b || (wchar_t)towlower(a) == b || (wchar_t)towupper(a) == b;
}
static int ascii_word(wchar_t c) { return c == '_' || iswalnum(c); }

/* Whether the search stays the same if `from` becomes `to`. */
static int ascii_same(const wchar_t *p, const wchar_t *kinds, int count, wchar_t from, wchar_t to, int cflags)
{
	if (ascii_word(from) != ascii_word(to)) return 0;
	for (int i = 0; i < count; i++) {
		if (kinds[i] == to) return 0;
		if (cflags & REG_ICASE && kinds[i] != from && (ascii_equal(kinds[i], from) != ascii_equal(kinds[i], to) || ascii_equal(from, kinds[i]) != ascii_equal(to, kinds[i]))) return 0;
	}
	for (; *p; p++) {
		int n = ascii_set(p), old[ASCII_KINDS], new[ASCII_KINDS];
		if (!n) { p += *p == '\\' && p[1]; continue; }
		int status = ascii_takes(p, n, 0, 0, kinds, count, cflags, old);
		if (status != ascii_takes(p, n, from, to, kinds, count, cflags, new)) return 0;
		if (!status && memcmp(old, new, count * sizeof *old)) return 0;
		p += n - 1;
	}
	return 1;
}

/* Returns 0 if there is no such search. A byte that is no character becomes 0xff, and ends the subject. */
static int ascii_search(struct ascii *a, const char *pattern, const char *subject, int cflags)
{
	static wchar_t p[ASCII_MAX], s[ASCII_MAX], kinds[ASCII_KINDS];
	static const char others[] = "ghijklmnopqrstuvwyzGHIJKLMNOPQRSTUVWYZ0123456789~@#%&;!\"/\1\2\3\4\5\6";
	int count = 0, n = 0, bad = -1, length = 0;
	for (int part = 0; part < 2; part++) {
		wchar_t *to = part ? s : p;
		const char *from = part ? subject : pattern, *start = from;
		for (n = 0; *from; n++) {
			int size = ascii_read(from, &to[n]), k = 0;
			if (n == ASCII_MAX - 2) return 0;
			if (part) a->at[n] = from - start;
			if (!size && !part) return 0;
			if (!size) { bad = n++; break; }
			from += size;
			for (; k < count && kinds[k] != to[n]; k++);
			if (k == count && count == ASCII_KINDS) return 0;
			if (k == count) kinds[count++] = to[n];
		}
		if (part) a->at[n] = from - start, length = n;
		to[n] = 0;
	}
	int digits = !strchr(pattern, '{');
	/* A code is a character as well, and \ with another character may be more than that. */
	if (strstr(pattern, "\\x")) return 0;
	for (int i = 0; p[i]; i++) if (p[i] == '\\' && p[i + 1] && p[++i] >= 0x80) return 0;
	for (int k = 0; k < count; k++) {
		const char *c = others;
		if (kinds[k] < 0x80) continue;
		for (; *c && ((*c >= '0' && *c <= '9' && !digits) || !ascii_same(p, kinds, count, kinds[k], *c, cflags)); c++);
		if (!*c) return 0;
		for (int i = 0; p[i]; i++) if (p[i] == kinds[k]) p[i] = *c;
		for (int i = 0; i < length; i++) if (i != bad && s[i] == kinds[k]) s[i] = *c;
		kinds[k] = *c;
	}
	for (n = 0; p[n]; n++) a->pattern[n] = p[n];
	a->pattern[n] = 0;
	for (n = 0; n < length; n++) a->subject[n] = n == bad ? 0xff : s[n];
	a->subject[n] = 0;
	return 1;
}
#endif

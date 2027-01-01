/* Every function between bytes and characters, with valid, broken and cut off
   sequences, pieces, limits and both encodings. A record is a hash. */
#include "gaps.h"
#include <limits.h>
#include <locale.h>
#include <uchar.h>
#include <wchar.h>

static uint64_t h = 14695981039346656037u, seed = 1;
static void add(const void *p, size_t n)
{
	for (size_t i = 0; i < n; i++) h = (h ^ ((const unsigned char *)p)[i]) * 1099511628211u;
}
static void number(long v) { add(&v, sizeof v); }
/* The value and the error of a call that failed. */
static void result(long v) { number(v); if (v < 0) number(errno); errno = 0; }
static void record(const char *what)
{
	printf("%s %016llx\n", what, (unsigned long long)h);
	h = 14695981039346656037u;
}
static uint32_t rnd(void)
{
	seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
	return seed * 0x2545f4914f6cdd1d >> 33;
}

static size_t bytes(char *s, size_t most)
{
	static const char *const parts[] = {"a", "z", "\x7f", "\xc3\xa9", "\xe3\x81\x82", "\xf0\x9f\x98\x80", "\xf4\x8f\xbf\xbf", "\xed\x9f\xbf", "\xee\x80\x80",
		"\x80", "\xbf", "\xc0\x80", "\xc1\xbf", "\xc2", "\xe0\x80\x80", "\xe0\x9f\xbf", "\xed\xa0\x80", "\xe3\x81", "\xf0\x8f\xbf\xbf", "\xf4\x90\x80\x80", "\xf5\x80\x80\x80",
		"\xf0\x9f", "\xf0\x9f\x98", "\xfe", "\xff", "\xe7z\xab", "\xe7\x8c\xc0", "\xf0\x9f\x99z"};
	size_t n = 0;
	int good = rnd() % 2;
	for (int k = rnd() % 8; k > 0; k--) {
		const char *p = parts[rnd() % (good ? 9 : sizeof parts / sizeof *parts)];
		size_t l = strlen(p);
		if (n + l >= most) break;
		memcpy(s + n, p, l);
		n += l;
	}
	s[n] = 0;
	return n;
}
static size_t wides(wchar_t *w)
{
	static const wchar_t set[] = {'a', 0x7f, 0x80, 0xe9, 0x7ff, 0x800, 0x3042, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x1f600, 0x10ffff,
		0xd800, 0xdf7f, 0xdf80, 0xdfff, 0x110000, INT_MAX, INT_MIN, -1};
	size_t n = rnd() % 9;
	int good = rnd() % 2;
	for (size_t i = 0; i < n; i++) w[i] = set[rnd() % (good ? 13 : 21)];
	w[n] = 0;
	return n;
}

static void single(void)
{
	/* All sequences of up to three bytes from the borders of the ranges. */
	static const unsigned char edge[] = {0, 1, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xc1, 0xc2, 0xdf, 0xe0, 0xe1, 0xec, 0xed, 0xee, 0xef, 0xf0, 0xf1, 0xf3, 0xf4, 0xf5, 0xff};
	enum { E = sizeof edge };
	for (int i = 0; i < E * E * E * E; i++) {
		char s[4] = {edge[i % E], edge[i / E % E], edge[i / E / E % E], edge[i / E / E / E]};
		size_t n = i % 5;
		wchar_t w = 0x5a5a;
		char16_t c16 = 0x5a5a;
		char32_t c32 = 0x5a5a;
		mbstate_t st = {0};
		result(mbrtowc(&w, s, n, &st)); number(w); number(mbsinit(&st)); add(&st, sizeof st);
		st = (mbstate_t){0};
		result(mbrtoc32(&c32, s, n, &st)); number(c32); add(&st, sizeof st);
		st = (mbstate_t){0};
		result(mbrtoc16(&c16, s, n, &st)); number(c16); add(&st, sizeof st);
		result(mbrtoc16(&c16, s, n, &st)); number(c16); add(&st, sizeof st);
		st = (mbstate_t){0};
		result(mbrlen(s, n, &st)); add(&st, sizeof st);
		w = 0x5a5a;
		result(mbtowc(&w, s, n)); number(w);
		result(mbtowc(0, s, n)); result(mblen(s, n));
	}
	record("sequences");
	for (long c = -3; c < 0x111000; c++) {
		char s[MB_LEN_MAX] = "zzz", t[MB_LEN_MAX] = "zzz";
		mbstate_t st = {0};
		result(wcrtomb(s, c, &st)); add(s, sizeof s);
		result(wctomb(t, c)); add(t, sizeof t);
		if (c % 5 == 0) { result(c32rtomb(t, c, &st)); add(t, sizeof t); }
		if (c < 0x10000) { result(c16rtomb(t, c, &st)); add(t, sizeof t); add(&st, sizeof st); }
	}
	record("characters");
	for (int i = 0; i < 40000; i++) {
		static const char16_t set[] = {0, 'a', 0xe9, 0xd7ff, 0xd800, 0xdbff, 0xdc00, 0xdfff, 0xe000, 0xffff};
		char t[MB_LEN_MAX] = "zzz";
		static mbstate_t st;
		result(c16rtomb(t, set[rnd() % 10], &st)); add(t, sizeof t); add(&st, sizeof st);
		if (rnd() % 20 == 0) { result(c16rtomb(0, 'a', &st)); add(&st, sizeof st); }
	}
	record("utf16");
}

static void pieces(void)
{
	for (int i = 0; i < 60000; i++) {
		char s[60];
		size_t n = bytes(s, sizeof s), at = 0;
		mbstate_t st = {0}, su = {0}, sv = {0};
		while (at <= n) {
			size_t k = rnd() % 4;
			if (at + k > n + 1) k = n + 1 - at;
			wchar_t w = 9;
			long r = mbrtowc(rnd() % 8 ? &w : 0, s + at, k, &st);
			result(r); number(w); add(&st, sizeof st);
			result(mbrlen(s + at, k, &su));
			char16_t c = 9;
			result(mbrtoc16(&c, s + at, k, &sv)); number(c); add(&sv, sizeof sv);
			if (r == -1 || !k) { at++; st = su = sv = (mbstate_t){0}; continue; }
			at += r == -2 ? k : r ? r : 1;
		}
		if (rnd() % 4 == 0) { result(mbrtowc(0, 0, 0, &st)); add(&st, sizeof st); }
	}
	record("pieces");
}

static void strings(void)
{
	for (int i = 0; i < 150000; i++) {
		char s[60], b[64];
		wchar_t w[12], out[64];
		size_t n = bytes(s, sizeof s), m = wides(w), room = rnd() % 40, limit = rnd() % 4 ? rnd() % (n + 2) : n + 1 + rnd() % 5;
		const char *p = s;
		const wchar_t *q = w;
		mbstate_t st = {0};
		memset(out, 0x5a, sizeof out);
		memset(b, 0x5a, sizeof b);
		result(mbstowcs(0, s, room)); result(mbstowcs(out, s, room)); add(out, sizeof out);
		result(mbsrtowcs(0, &p, room, &st)); number(p - s); st = (mbstate_t){0};
		result(mbsrtowcs(out, &p, room, &st)); number(p ? p - s : -1); add(out, sizeof out); add(&st, sizeof st);
		p = s; st = (mbstate_t){0};
		result(mbsnrtowcs(0, &p, limit, room, &st)); number(p - s); st = (mbstate_t){0};
		result(mbsnrtowcs(out, &p, limit, room, &st)); number(p ? p - s : -1); add(out, sizeof out); add(&st, sizeof st);
		result(wcstombs(0, w, room)); result(wcstombs(b, w, room)); add(b, sizeof b);
		st = (mbstate_t){0};
		result(wcsrtombs(0, &q, room, &st)); number(q - w);
		result(wcsrtombs(b, &q, room, &st)); number(q ? q - w : -1); add(b, sizeof b);
		q = w; limit = rnd() % 12;
		if (limit > m + 1) limit = m + 1;
		result(wcsnrtombs(0, &q, limit, room, &st)); number(q - w);
		result(wcsnrtombs(b, &q, limit, room, &st)); number(q ? q - w : -1); add(b, sizeof b);
	}
	record("strings");
}

int main(void)
{
	setvbuf(stdout, 0, _IOLBF, 0);
	for (int utf = 0; utf < 2; utf++) {
		printf("%s\n", setlocale(LC_CTYPE, utf ? "C.UTF-8" : "C"));
		single();
		pieces();
		strings();
		mbstate_t st = {0};
		R("mbrtowc nothing", mbrtowc(0, "", 1, &st));
		R("mbtowc null", mbtowc(0, 0, 0));
		R("mblen null", mblen(0, 0));
		R("wctomb null", wctomb(0, 0));
		R("wcrtomb null", wcrtomb(0, 0x3042, &st));
		R("c32rtomb null", c32rtomb(0, 0x3042, &st));
		R("mbsinit null", mbsinit(0));
		/* The hidden states. */
		R("part", mbrtowc(0, "\xe3", 1, 0));
		R("other state", mbrlen("a", 1, 0));
		R("rest", mbrtowc(0, "\x81\x82", 2, 0));
		R("c16 part", c16rtomb((char[MB_LEN_MAX]){0}, 0xd83d, 0));
		R("c16 rest", c16rtomb((char[MB_LEN_MAX]){0}, 0xde00, 0));
	}
}

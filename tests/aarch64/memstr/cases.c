/* Memory and string functions at the edges of mapped memory.
 * usage: cases SECTION
 * Every object is placed so that it ends directly before an unreadable page or
 * starts directly after one, or at every offset of two 16-byte blocks. Each
 * line has a hash over results, errno and the bytes in and around the
 * destination, and the number of calls. run.py compares the lines. */
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <wchar.h>

#define PAGE 4096
#define SPAN ((2 << 20) + 4 * PAGE)
#define SMALL 300
#define LEN(a) (sizeof(a) / sizeof *(a))
typedef unsigned char U;
/* Three areas between unreadable pages; last points at the end of each. */
static U *area[3], *last[3];
static uint64_t hash, calls;
static uint32_t seed = 1;

static unsigned rnd(unsigned n) { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; return seed % n; }
static void mix(uint64_t x) { hash = (hash ^ x) * 0x9e3779b97f4a7c15u; hash ^= hash >> 29; }
static void bytes(const void *p, size_t n) { const U *s = p; uint64_t w; for (; n >= 8; s += 8, n -= 8) { __builtin_memcpy(&w, s, 8); mix(w); } while (n--) mix(*s++); }
static void line(const char *name, long k) { printf("%s %ld %016llx %llu\n", name, k, (unsigned long long)hash, (unsigned long long)calls); hash = 0; calls = 0; }
/* A result pointer as an offset; null is distinct from every offset. */
static void at(const void *r, const void *base) { calls++; mix(r ? (uint64_t)((const U *)r - (const U *)base) : 1ull << 60); }
static void val(uint64_t v) { calls++; mix(v); }
/* The loops do not call the functions under test. */
static void put(void *p, int c, size_t n) { volatile U *d = p; while (n--) *d++ = c; }
static void fill(void *p, size_t n, unsigned salt) { U *d = p; for (size_t i = 0; i < n; i++) d[i] = (i * 167 + salt + (i >> 8)) | 1; }
/* Hash n bytes at p with up to 48 on each side, as far as they are mapped. */
static void around(int a, const U *p, size_t n)
{
	const U *lo = p - area[a] > 48 ? p - 48 : area[a], *hi = last[a] - (p + n) > 48 ? p + n + 48 : last[a];
	bytes(lo, hi - lo);
}
static const size_t LARGE[] = {511, 512, 1000, 2047, 2048, 2049, 4095, 4096, 4097, 8191, 20000, 65535, 65536, 65537, 65599, 131072, (1 << 20) + 17};

static void copies(void)
{
	void *(*const f[])(void *, const void *, size_t) = {memcpy, mempcpy, memmove};
	for (size_t k = 0; k < 3; k++) {
		fill(area[1], PAGE, k);
		for (int n = 0; n <= SMALL; n++) {
			for (int d = 0; d < 32; d++) for (int s = 0; s < 32; s++) {
				put(area[0], 0, 400);
				at(f[k](area[0] + 32 + d, area[1] + s, n), area[0]);
				bytes(area[0], 400);
			}
			for (int d = 0; d < 2; d++) for (int s = 0; s < 2; s++) {
				U *to = d ? last[0] - n : area[0], *from = s ? last[1] - n : area[1];
				fill(from, n, n); put(to, 0, n);
				at(f[k](to, from, n), to); around(0, to, n);
			}
			line("copy", k * 1000 + n);
		}
		for (size_t i = 0; i < LEN(LARGE); i++) {
			size_t n = LARGE[i];
			fill(area[1], n + 32, i);
			for (int d = 0; d < 32; d += 5) for (int s = 0; s < 32; s += 7) {
				put(area[0], 0, n + 100);
				at(f[k](area[0] + d, area[1] + s, n), area[0]); bytes(area[0], n + 100);
			}
			fill(last[1] - n, n, i); at(f[k](last[0] - n, last[1] - n, n), area[0]); around(0, last[0] - n, n);
			line("copy-large", k * 1000 + i);
		}
	}
}

static void moves(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int shift = -SMALL - 4; shift <= SMALL + 4; shift++) {
			U *s = area[0] + 400 + n % 32, *d = s + shift;
			fill(area[0], 1100, n);
			at(memmove(d, s, n), s); bytes(area[0], 1100);
		}
		line("move", n);
	}
	static const int SHIFT[] = {1, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 1000, 4096, 5000};
	for (size_t i = 0; i < LEN(LARGE); i++) {
		size_t n = LARGE[i];
		for (size_t j = 0; j < LEN(SHIFT); j++) for (int up = 0; up < 2; up++) for (int o = 0; o < 32; o += 9) {
			fill(area[0], n + 5100, i + j);
			U *a = area[0] + o, *b = a + SHIFT[j];
			at(up ? memmove(b, a, n) : memmove(a, b, n), a); bytes(area[0], n + 5100);
			bcopy(a, b, n); bytes(area[0], n + 5100);
		}
		line("move-large", i);
	}
}

static void sets(void)
{
	static const int VALUE[] = {0, 1, 0xff, 0x141, -1, 0x100};
	for (int n = 0; n <= SMALL; n++) {
		for (size_t v = 0; v < LEN(VALUE); v++) {
			for (int d = 0; d < 32; d++) { put(area[0], 0x5a, 400); at(memset(area[0] + 32 + d, VALUE[v], n), area[0]); bytes(area[0], 400); }
			put(last[0] - 400, 0x5a, 400); at(memset(last[0] - n, VALUE[v], n), area[0]); bytes(last[0] - 400, 400);
			put(area[0], 0x5a, 400); at(memset(area[0], VALUE[v], n), area[0]); bytes(area[0], 400);
		}
		put(area[0], 0x5a, 400); bzero(area[0] + n % 32, n); bytes(area[0], 400);
		put(area[0], 0x5a, 400); explicit_bzero(area[0] + n % 32, n); bytes(area[0], 400);
		line("set", n);
	}
	for (size_t i = 0; i < LEN(LARGE); i++) {
		size_t n = LARGE[i];
		for (int v = 0; v < 2; v++) for (int d = 0; d < 64; d += 3) {
			put(area[0], 0x5a, n + 200); at(memset(area[0] + 64 + d, VALUE[v], n), area[0]); bytes(area[0], n + 200);
			put(last[0] - n - d - 100, 0x5a, n + d + 100); at(memset(last[0] - n - d, VALUE[v], n), area[0]); bytes(last[0] - n - d - 100, n + d + 100);
		}
		line("set-large", i);
	}
}

static void compares(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 64; o++) for (int end = 0; end < 2; end++) {
			U *a = end ? last[0] - n - (o & 7) : area[0] + (o & 31), *b = end ? last[1] - n - (o >> 3) : area[1] + (o * 7 & 31);
			fill(a, n, 3); fill(b, n, 3);
			val(memcmp(a, b, n)); val(bcmp(a, b, n));
			if (o < 4) for (int p = 0; p < n; p++) {
				/* A later difference has the other sign. */
				b[p] ^= 0x80; b[n - 1] ^= p == n - 1 ? 0 : 0x81;
				val(memcmp(a, b, n)); val(memcmp(b, a, n)); val(memcmp(a, b, p));
				b[p] ^= 0x80; b[n - 1] ^= p == n - 1 ? 0 : 0x81;
			}
		}
		line("compare", n);
	}
	for (size_t i = 0; i < LEN(LARGE); i++) {
		size_t n = LARGE[i];
		fill(area[0], n + 32, 9);
		for (int o = 0; o < 17; o += 4) {
			__builtin_memmove(area[1] + 5, area[0] + o, n);
			val(memcmp(area[0] + o, area[1] + 5, n));
			for (int k = 0; k < 40; k++) { size_t p = rnd(n); U c = area[1][5 + p]; area[1][5 + p] = rnd(256); val(memcmp(area[0] + o, area[1] + 5, n)); area[1][5 + p] = c; }
		}
		line("compare-large", i);
	}
}

/* s holds n bytes and is followed by a zero; the bytes before it are decoys. */
static void search_one(const U *s, int n, int key)
{
	const char *t = (const char *)s;
	at(memchr(s, key, n + 1), s); at(memchr(s, key, n), s); at(memrchr(s, key, n), s);
	at(strchr(t, key), s); at(strchrnul(t, key), s); at(strrchr(t, key), s); at(rindex(t, key), s);
	at(memchr(s, 0, SIZE_MAX), s); at(memchr(s, 0, SIZE_MAX / 2 + 1), s);
	val(strlen(t)); val(strnlen(t, SIZE_MAX)); val(strnlen(t, n)); val(strnlen(t, n / 2)); val(strnlen(t, n + 1));
}
static void searches(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 34; o++) {
			U *s = o < 32 ? area[0] + PAGE - 64 + o * 3 : o == 32 ? last[0] - n - 1 : area[0];
			if (s > area[0]) { put(s - 20, 0, 20); s[-1] = 'k'; s[-3] = 'k'; }
			put(s, 'a', n); s[n] = 0;
			if (o < 32) put(s + n + 1, 'k', 40);
			search_one(s, n, 'k'); search_one(s, n, 0); search_one(s, n, 'k' + 256); search_one(s, n, 'a');
			for (int p = 0; p < n; p += o < 32 ? 1 + p / 40 * 3 : 1) {
				s[p] = 'k'; s[n - 1] = p % 3 ? s[n - 1] : 'k';
				search_one(s, n, 'k');
				s[p] = 0x80; at(strchr((char *)s, 0x80), s); at(strchr((char *)s, -128), s); at(memchr(s, -128, n), s);
				s[p] = s[n - 1] = 'a';
			}
			/* The bound may reach into the unreadable page behind a match or a zero. */
			val(strnlen((char *)s, 10000)); if (n) { s[n - 1] = 'z'; at(memchr(s, 'z', 100000), s); }
		}
		line("search", n);
	}
	for (size_t i = 0; i < LEN(LARGE); i++) {
		int n = LARGE[i];
		for (int o = 0; o < 18; o++) { U *s = o < 17 ? area[0] + o : last[0] - n - 1; put(s, 'a', n); s[n] = 0; search_one(s, n, 'k'); s[n - 1 - o] = 'k'; s[n / 2] = 'k'; search_one(s, n, 'k'); }
		line("search-large", i);
	}
}

static int sign(int x) { return (x > 0) - (x < 0); }
static void order_one(const char *a, const char *b, int n)
{
	val(strcmp(a, b)); val(strcmp(b, a)); val(strcasecmp(a, b)); val(sign(strcoll(a, b))); val(strverscmp(a, b) > 0);
	for (int k = -2; k <= 2; k++) if (n + k >= 0) { val(strncmp(a, b, n + k)); val(strncmp(b, a, n + k)); val(strncasecmp(a, b, n + k)); }
	val(strncmp(a, b, SIZE_MAX));
}
static void orders(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 20; o++) {
			/* At the end of the area, and across a page boundary inside it. */
			U *a = o < 4 ? last[0] - n - 1 - (o & 1) * 5 : area[0] + PAGE - o * 9 % 70, *b = o < 4 ? last[1] - n - 1 - (o >> 1) * 3 : area[1] + PAGE - o * 23 % 90;
			for (int i = 0; i < n; i++) a[i] = b[i] = 'A' + i * 7 % 50;
			a[n] = b[n] = 0;
			order_one((char *)a, (char *)b, n);
			for (int p = 0; p < n; p += o < 4 ? 1 : 5) {
				U c = b[p];
				b[p] = c ^ 0x20; order_one((char *)a, (char *)b, p);
				b[p] = c | 0x80; order_one((char *)a, (char *)b, p);
				b[p] = 0; order_one((char *)a, (char *)b, p);
				b[p] = c;
			}
		}
		line("order", n);
	}
}

static void strings(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 36; o++) {
			U *s = o < 32 ? area[1] + PAGE - 40 + o * 5 : last[1] - n - 1;
			for (int i = 0; i < n; i++) s[i] = 1 + (i * 31 + n) % 255;
			s[n] = 0;
			char *t = (char *)s;
			for (int end = 0; end < 2; end++) {
				U *lo = area[0], *d;
#define TRY(size, call) d = end ? last[0] - (size) : lo + 64 + o; put(end ? last[0] - 900 : lo, 'x', 900); { char *D = (char *)d; call; } bytes(end ? last[0] - 900 : lo, 900)
				TRY(n + 1, at(strcpy(D, t), d));
				TRY(n + 1, at(stpcpy(D, t), d));
				TRY(n + 1, at(memccpy(D, t, 0, n + 1), d));
				TRY(n + 1, at(memccpy(D, t, 0, 100000), d));
				TRY(n + 6, (put(d, 'q', 5), d[5] = 0, at(strcat(D, t), d)));
				static const int DELTA[] = {-40, -17, -16, -1, 0, 1, 2, 15, 16, 17, 40, 200};
				for (size_t k = 0; k < LEN(DELTA); k++) {
					int m = n + DELTA[k];
					if (m < 0) continue;
					int w = m < n ? m : n;
					TRY(m, at(strncpy(D, t, m), d));
					TRY(m, at(stpncpy(D, t, m), d));
					TRY(m, val(strlcpy(D, t, m)));
					TRY(w + 4, (put(d, 'q', 3), d[3] = 0, at(strncat(D, t, m), d)));
					TRY(m + 3, (put(d, 'q', 3), d[3 - !m] = 0, val(strlcat(D, t, m + 3))));
				}
#undef TRY
			}
			/* Without a terminator the bound alone ends the source. */
			U *e = last[1] - n;
			fill(e, n, n);
			put(area[0], 'x', 900); at(strncpy((char *)area[0] + o, (char *)e, n), area[0]); at(stpncpy((char *)area[0] + o + 400, (char *)e, n), area[0]); bytes(area[0], 900);
			val(strnlen((char *)e, n));
		}
		line("string", n);
	}
}

static void tokens(void)
{
	static const char *const SET[] = {"", ",", ",; ", "abcdefgh", "\x7f\x80\xff\x3f\x40\xc0\xbf", "z"};
	static char many[256];
	for (int i = 0; i < 255; i++) many[i] = i + 1;
	many['q' - 1] = 1;
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 40; o++) {
			char *s = (char *)(o < 20 ? last[0] - n - 1 : area[0] + o);
			for (int i = 0; i < n; i++) s[i] = rnd(6) ? 'b' + rnd(3) * (o & 1) : "a,; \x80\xff"[rnd(6)];
			s[n] = 0;
			for (size_t k = 0; k <= LEN(SET); k++) {
				size_t l = k < LEN(SET) ? strlen(SET[k]) : 255;
				char *set = (char *)last[1] - l - 1;
				strcpy(set, k < LEN(SET) ? SET[k] : many);
				val(strspn(s, set)); val(strcspn(s, set)); at(strpbrk(s, set), s);
				char *copy = (char *)last[2] - n - 1, *save, *q = copy;
				strcpy(copy, s); for (char *p = strtok_r(copy, set, &save); p; p = strtok_r(0, set, &save)) at(p, copy);
				bytes(copy, n + 1); strcpy(copy, s); while (q) at(strsep(&q, set), copy);
				bytes(copy, n + 1);
			}
		}
		line("token", n);
	}
}

static void find_one(char *h, size_t n, char *w, size_t m)
{
	at(strstr(h, w), h); at(strcasestr(h, w), h); at(memmem(h, n, w, m), h); at(memmem(h, n + 1, w, m + 1), h);
}
static void finds(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 500; o++) {
			int m = o % 5 == 4 ? rnd(n + 3) : rnd(12), letters = 1 + o % 4;
			char *h = (char *)(o % 3 ? last[0] - n - 1 : area[0] + rnd(64)), *w = (char *)last[1] - m - 1;
			for (int i = 0; i < n; i++) h[i] = (o & 8 ? 'A' : 'a') + rnd(letters);
			h[n] = 0;
			for (int i = 0; i < m; i++) w[i] = 'a' + rnd(letters);
			/* Often take the needle from the haystack, sometimes with one change. */
			if (o & 1 && m <= n) { int p = rnd(n - m + 1); for (int i = 0; i < m; i++) w[i] = h[p + i]; if (o & 2 && m) w[rnd(m)] ^= 1; }
			w[m] = 0;
			find_one(h, n, w, m);
			if (n) { int p = rnd(n); char c = h[p]; h[p] = 0; at(memmem(h, n, w, m), h); at(strstr(h, w), h); h[p] = c; }
		}
		line("find", n);
	}
	for (int k = 0; k < 40; k++) {
		int n = 2000 + rnd(70000), m = 1 + rnd(k % 2 ? 60 : 3000), letters = 1 + k % 5;
		char *h = (char *)last[0] - n - 1, *w = (char *)last[1] - m - 1;
		for (int i = 0; i < n; i++) h[i] = 'a' + rnd(letters) * !(k % 3 == 1 && i % 97);
		h[n] = 0;
		for (int t = 0; t < 12; t++) { int p = n - m - rnd(n - m) / (t + 1); for (int i = 0; i < m; i++) w[i] = h[p + i]; w[m] = 0; if (t & 1) w[rnd(m)] ^= 3; find_one(h, n, w, m); }
		line("find-large", k);
	}
}

static void wides(void)
{
	for (int n = 0; n <= SMALL; n++) {
		for (int o = 0; o < 12; o++) {
			wchar_t *s = o < 8 ? (wchar_t *)area[0] + PAGE / 4 - 12 + o * 3 : (wchar_t *)last[0] - n - 1, *t = (wchar_t *)last[1] - n - 1 - o % 4, *d;
			s[-(o < 8)] = 0;
			for (int i = 0; i < n; i++) s[i] = t[i] = 'a' + (i % 5 << 8 * (i % 4));
			s[n] = t[n] = 0;
			val(wcslen(s)); val(wcsnlen(s, n)); val(wcsnlen(s, n / 2)); val(wcsnlen(s, SIZE_MAX)); val(wcscmp(s, t)); val(wcsncmp(s, t, n)); val(wmemcmp(s, t, n + 1));
			for (int p = 0; p < n; p += 1 + p / 30) {
				wchar_t c = s[p];
				for (int k = 0; k < 4; k++) {
					s[p] = (wchar_t[]){'k', 0, 0x80000001, 0xff000000}[k];
					val(wcslen(s)); val(wcsnlen(s, n)); at(wcschr(s, 'k'), s); at(wcsrchr(s, 'k'), s); at(wmemchr(s, 'k', n), s); val(wcscmp(s, t)); val(wcscmp(t, s)); val(wcsncmp(s, t, p)); val(wcsncmp(s, t, p + 1)); val(wmemcmp(s, t, n));
				}
				s[p] = c;
			}
#define TRY(size, call) d = (wchar_t *)last[2] - (size); put(last[2] - 1600, 'x', 1600); call; bytes(last[2] - 1600, 1600)
			TRY(n + 1, at(wcscpy(d, s), d)); TRY(n + 1, at(wcpcpy(d, s), d)); TRY(n + 9, at(wcsncpy(d, s, n + 9), d)); TRY(n, at(wcpncpy(d, s, n), d)); TRY(n / 2, at(wcsncpy(d, s, n / 2), d));
			TRY(n, at(wmemcpy(d, s, n), d)); TRY(n, at(wmemset(d, 'k' + o * 256, n), d)); TRY(n, at(wmemset(d, 0x01010101, n), d)); TRY(n + 3, (d[0] = 'y', d[1] = 0, at(wcscat(d, s), d))); TRY(n + 1, val(wcsxfrm(d, s, n + 1)));
#undef TRY
			at(wcsstr(s, L"\0"), s); if (n > 3) at(wcsstr(s, t + n - 3), s);
		}
		line("wide", n);
	}
}

static int character(U *p, int utf)
{
	static const char *const PART[] = {"\xc3\xa9", "\xe3\x81\x82", "\xf0\x9f\x98\x80", "\xed\x9f\xbf", "\xee\x80\x80", "\xef\xbf\xbf", "\xf4\x8f\xbf\xbf", "\xe0\xa0\x80", "\xc2\x80", "\xdf\xbf",
		"\xed\xa0\x80", "\xe0\x9f\xbf", "\xc0\x80", "\xf4\x90\x80\x80", "\xf0\x8f\xbf\xbf", "\x80", "\xff", "\xe3\x81", "\xf0\x9f\x98", "\xc3", "\xe3", "\xc1\xbf"};
	const char *q = PART[rnd(utf ? 10 : LEN(PART))];
	int n = 0;
	while (q[n]) { p[n] = q[n]; n++; }
	return n;
}
static void convert_one(U *s, int n)
{
	wchar_t *d;
	mbstate_t st;
	const char *p;
	static const int ROOM[] = {0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 33, 64, 1000};
#define RESULT(call) errno = 0; val(call); mix(errno); bytes(last[2] - 5000, 5000)
	/* If a pending character turns out invalid, musl points before the string
	 * and velc at its start. */
#define SOURCE at(p + (pending && p == (char *)s - 1), s)
	errno = 0; val(mbstowcs(0, (char *)s, 0)); mix(errno);
	for (size_t i = 0; i < LEN(ROOM); i++) {
		int m = ROOM[i];
		d = (wchar_t *)last[2] - m;
		put(last[2] - 5000, 'x', 5000);
		RESULT(mbstowcs(d, (char *)s, m));
		/* With a pending state and no room musl writes behind the destination. */
		for (int pending = 0; pending < 1 + (m > 0); pending++) {
			__builtin_memset(&st, 0, sizeof st); p = "\xe3";
			if (pending) val(mbrtowc(0, p, 1, &st));
			p = (char *)s; RESULT(mbsrtowcs(d, &p, m, &st));
			SOURCE; mix(mbsinit(&st));
			__builtin_memset(&st, 0, sizeof st);
			if (pending) val(mbrtowc(0, "\xe3", 1, &st));
			int limit = pending ? n + 1 : (int)rnd(n + 2);
			p = (char *)s; RESULT(mbsnrtowcs(d, &p, limit, m, &st)); SOURCE; mix(mbsinit(&st));
			__builtin_memset(&st, 0, sizeof st); p = (char *)s; RESULT(mbsnrtowcs(0, &p, limit, m, &st)); mix(mbsinit(&st));
		}
	}
	/* A source without a terminator ends at the byte limit. */
	__builtin_memset(&st, 0, sizeof st);
	U *e = last[1] - n; __builtin_memmove(e, s, n); p = (char *)e; d = (wchar_t *)last[2] - 1000;
	RESULT(mbsnrtowcs(d, &p, n, 1000, &st)); at(p, e); mix(mbsinit(&st));
#undef SOURCE
#undef RESULT
}
static void converts(void)
{
	for (int utf = 0; utf < 2; utf++) {
		if (!setlocale(LC_ALL, utf ? "C.UTF-8" : "C")) exit(3);
		for (int n = 0; n < 120; n++) {
			for (int o = 0; o < 24; o++) {
				U text[200];
				int at = 0;
				while (at < n) { if (rnd(o % 6 + 1) * 3 < 3 && o % 6) text[at++] = 1 + rnd(127); else if (o % 6) at += character(text + at, o & 1); else text[at++] = 'a' + at % 20; }
				text[at] = 0;
				U *s = o & 8 ? area[0] + PAGE - rnd(60) : last[0] - at - 1;
				__builtin_memmove(s, text, at + 1);
				convert_one(s, at);
			}
			line("convert", utf * 1000 + n);
		}
	}
}

static const struct { const char *name; void (*run)(void); } SECTION[] = {{"copies", copies}, {"moves", moves}, {"sets", sets}, {"compares", compares}, {"searches", searches},
	{"orders", orders}, {"strings", strings}, {"tokens", tokens}, {"finds", finds}, {"wides", wides}, {"converts", converts}};
int main(int argc, char **argv)
{
	for (int i = 0; i < 3; i++) {
		U *p = mmap(0, SPAN + 2 * PAGE, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		if (p == MAP_FAILED || mprotect(p + PAGE, SPAN, PROT_READ | PROT_WRITE)) return 2;
		area[i] = p + PAGE; last[i] = area[i] + SPAN;
	}
	for (size_t i = 0; i < LEN(SECTION); i++) {
		if (argc < 2) puts(SECTION[i].name);
		else if (!strcmp(argv[1], SECTION[i].name)) { SECTION[i].run(); puts("end"); return 0; }
	}
	return argc < 2 ? 0 : 2;
}

/* Zone files: a time (8 bytes), file */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"TZif2", "TZif3", "TZif\0", "\nCET-1CEST,M3.5.0,M10.5.0/3\n", "\nUTC0\n", "\n\n", "CET", 0};
const size_t fuzz_max = 600;
static char names[2][32];
static int file[2];
void fuzz_setup(void)
{
	for (int i = 0; i < 2; i++) {
		file[i] = memfd_create("zone", 0);
		snprintf(names[i], sizeof names[i], ":/proc/self/fd/%d", file[i]);
		if (file[i] < 0) abort();
	}
}
static uint32_t at(const unsigned char *p) { return (uint32_t)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; }
/* The end of one data block that is as RFC 9636 wants it, or 0. */
static size_t block(const unsigned char *b, size_t n, size_t from, size_t width)
{
	if (from > n || n - from < 44 || memcmp(b + from, "TZif", 4)) return 0;
	const unsigned char *h = b + from + 20, *p = b + from + 44;
	size_t ut = at(h), std = at(h + 4), leaps = at(h + 8), times = at(h + 12), types = at(h + 16), chars = at(h + 20);
	if ((ut | std | leaps | times | types | chars) > n || !types || !chars || (ut && ut != types) || (std && std != types)) return 0;
	size_t length = times * (width + 1) + types * 6 + chars + leaps * (width + 4) + ut + std;
	if (length > n - from - 44) return 0;
	const unsigned char *ids = p + times * width, *type = ids + times;
	for (size_t i = 0; i < times; i++) {
		if (ids[i] >= types) return 0;
		if (!i) continue;
		long long x = 0, y = 0;
		for (size_t k = 0; k < width; k++) x = (unsigned long long)x << 8 | p[(i - 1) * width + k], y = (unsigned long long)y << 8 | p[i * width + k];
		if (width == 4) x = (int32_t)x, y = (int32_t)y;
		if (x >= y) return 0;
	}
	for (size_t i = 0; i < types; i++) if (type[6 * i + 5] >= chars || type[6 * i + 4] > 1 || (int32_t)at(type + 6 * i) > 100000 || (int32_t)at(type + 6 * i) < -100000) return 0;
	if (type[6 * types + chars - 1]) return 0;
	return from + 44 + length;
}
/* Put the indexes of a block into their tables; chance seldom does it. */
static void repair(unsigned char *b, size_t n, size_t from, size_t width)
{
	if (from > n || n - from < 44) return;
	const unsigned char *h = b + from + 20;
	size_t times = at(h + 12), types = at(h + 16), chars = at(h + 20), start = from + 44 + times * width;
	if (times > n || !types || types > n || !chars || chars > n || start + times + 6 * types + chars > n) return;
	for (size_t i = 0; i < times; i++) b[start + i] %= types;
	unsigned char *type = b + start + times;
	for (size_t i = 0; i < types; i++) type[6 * i] = -(type[6 * i] & 1), type[6 * i + 1] = type[6 * i], type[6 * i + 4] &= 1, type[6 * i + 5] %= chars;
	type[6 * types + chars - 1] = 0;
}
static int good(const unsigned char *b, size_t n)
{
	size_t end = block(b, n, 0, 4);
	if (!end) return 0;
	if (b[4] == '1') return end == n;
	if (b[4] < '2' || !(end = block(b, n, end, 8))) return 0;
	if (n - end < 2 || b[end] != '\n' || b[n - 1] != '\n' || memchr(b + end + 1, '\n', n - end - 2) || memchr(b + end, 0, n - end)) return 0;
	int digits = 0;         /* the last line is a TZ string; target tz tries those that are wrong */
	for (size_t i = end; i < n; i++) if ((digits = b[i] >= '0' && b[i] <= '9' ? digits + 1 : 0) > 3 || b[i] == 'M') return digits <= 3 && memmem(b + end, n - end, "M3.5.0,M10.5.0/3\n", 17);
	return 1;
}
/* A file that is right, made from the input: numbers, types, names, times. */
static size_t put32(unsigned char *b, uint32_t v) { b[0] = v >> 24, b[1] = v >> 16, b[2] = v >> 8, b[3] = v; return 4; }
static size_t make(unsigned char *b)
{
	static const char *const ends[] = {"\n\n", "\nCET-1CEST,M3.5.0,M10.5.0/3\n", "\nUTC0\n", "\n<-03>3<-02>,M3.5.0/-2,M10.5.0/-1\n", "\nEST5EDT,M3.2.0,M11.1.0\n", "\nX-13\n", "\nA1B,J60,J300/25\n", "\nA-1B,0/0,364/26\n"};
	unsigned times = byte() % 9, types = 1 + byte() % 4, how = byte();
	unsigned char part_of_types[24], ids[8];
	for (unsigned i = 0; i < types; i++) {
		put32(part_of_types + 6 * i, ((int)byte() - 128) * 450);
		part_of_types[6 * i + 4] = byte() & 1, part_of_types[6 * i + 5] = byte() % 12;
	}
	for (unsigned i = 0; i < times; i++) ids[i] = byte() % types;
	size_t n = 0, start = left();
	const unsigned char *moves = part(start < 2 * times ? 0 : 2 * times);
	for (int width = 4; width <= (how & 1 ? 4 : 8); width += 4) {
		memset(b + n, 0, 20), memcpy(b + n, "TZif", 4), b[n + 4] = how & 1 ? '1' : '2', n += 20;
		n += put32(b + n, how & 2 ? types : 0), n += put32(b + n, how & 4 ? types : 0), n += put32(b + n, 0);
		n += put32(b + n, times), n += put32(b + n, types), n += put32(b + n, 12);
		long long t = -1500000000 + (how & 8 ? 0 : 1000000000);
		for (unsigned i = 0; i < times; i++) {
			/* Steps of hours up to some years. */
			t += 1 + (moves ? moves[2 * i] << 8 | moves[2 * i + 1] : i * 1000) * 3600ll;
			if (width == 8) n += put32(b + n, t >> 32);
			n += put32(b + n, t);
		}
		memcpy(b + n, ids, times), n += times, memcpy(b + n, part_of_types, 6 * types), n += 6 * types;
		memcpy(b + n, "STD\0DST\0-07\0", 12), n += 12;
		if (how & 4) memset(b + n, 0, types), n += types;
		if (how & 2) memset(b + n, 0, types), n += types;
	}
	if (!(how & 1)) strcpy((char *)b + n, ends[how >> 4 & 7]), n += strlen(ends[how >> 4 & 7]);
	return n;
}
void fuzz_one(void)
{
	static int turn;
	long long when = 0;
	for (int i = 0; i < 8; i++) when = (unsigned long long)when << 8 | byte();
	unsigned char b[700];
	size_t n = left() < 600 ? left() : 600;
	memcpy(b, rest(), n);
	if (when & 8) n = make(b);
	else if (when & 7) {
		repair(b, n, 0, 4);
		size_t second = block(b, n, 0, 4);
		if (second) repair(b, n, second, 8);
	}
	if (uncompared("tzif-malformed", !good(b, n))) return;
	int f = file[turn ^= 1];
	/* Another file behind the old mapping of the same name would change it. */
	setenv("TZ", "RESET0", 1), tzset();
	if (ftruncate(f, 0) || pwrite(f, b, n, 0) != (ssize_t)n) abort();
	setenv("TZ", names[turn], 1), tzset();
	put_text("tzname[0]", tzname[0]), put_text("tzname[1]", tzname[1]), put_int("timezone", timezone), put_int("daylight", daylight);
	const time_t times[] = {when, (time_t)(when % 4102444800), 0, 1729990800, 951782400, -3000000000};
	for (int i = 0; i < 6; i++) for (int k = 0; k < 2; k++) {
		struct tm t = {0};
		if (!k) {
			int done = !!localtime_r(times + i, &t);
			put_int("localtime", done);
			if (unspecified("tz-failed-tm", !done)) memset(&t, 0, sizeof t);
		}
		else gmtime_r(times + i, &t), t.tm_isdst = i % 3 - 1, put_int("mktime", mktime(&t));
		const int parts[] = {t.tm_sec, t.tm_min, t.tm_hour, t.tm_mday, t.tm_mon, t.tm_year, t.tm_wday, t.tm_yday, t.tm_isdst};
		put("tm", parts, sizeof parts), put_int("gmtoff", t.tm_gmtoff), put_text("zone", t.tm_zone);
	}
}

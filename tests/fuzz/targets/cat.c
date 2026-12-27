/* Message catalogues: set, message, file */
#define _GNU_SOURCE
#include <nl_types.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\xff\x88\xff\x89", "\0", 0};
const size_t fuzz_max = 400;
static char name[64];
static int file;
void fuzz_setup(void)
{
	file = memfd_create("cat", 0);
	snprintf(name, sizeof name, "/proc/self/fd/%d", file);
	if (file < 0) abort();
}
static uint32_t at(const unsigned char *p) { return (uint32_t)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]; }
/* 0: a file as POSIX gencat writes it, 1: something lies outside, 2: a table is not sorted */
static int judge(const unsigned char *b, size_t n)
{
	size_t sets, msgs, strings;
	int sorted = 1;
	if (n < 20) return n >= 12 && at(b + 8) + 20 == n;     /* catopen refuses it, unless this sum wraps */
	sets = at(b + 4), msgs = 20 + (size_t)at(b + 12), strings = 20 + (size_t)at(b + 16);
	if (20 + 12 * sets > n) return 1;
	for (size_t s = 0; s < sets; s++) {
		const unsigned char *set = b + 20 + 12 * s;
		size_t count = at(set + 4), first = at(set + 8);
		if (s && at(set) <= at(set - 12)) sorted = 0;
		if (msgs + 12 * (first + count) > n) return 1;
		for (size_t m = 0; m < count; m++) {
			const unsigned char *msg = b + msgs + 12 * (first + m);
			size_t from = strings + at(msg + 8);
			if (m && at(msg) <= at(msg - 12)) sorted = 0;
			if (from >= n || !memchr(b + from, 0, n - from)) return 1;
		}
	}
	return sorted ? 0 : 2;
}
void fuzz_one(void)
{
	int set = byte(), msg = byte();
	unsigned char b[400];
	size_t n = left() < sizeof b ? left() : sizeof b;
	memcpy(b, rest(), n);
	/* The length in the header is right more often than chance would have it. */
	if (n >= 20 && b[8] != 0xee) b[8] = b[9] = 0, b[10] = (n - 20) >> 8, b[11] = n - 20;
	/* Put the first index of each set and the places of the texts into the file, for most inputs. */
	if (n > 20 && msg & 3 && 20 + 12 * (size_t)at(b + 4) <= n && 20 + (size_t)at(b + 12) < n && 20 + (size_t)at(b + 16) < n) {
		size_t entries = (n - 20 - at(b + 12)) / 12, bytes = n - 20 - at(b + 16);
		for (size_t s = 0; s < at(b + 4) && entries; s++) {
			unsigned char *p = b + 20 + 12 * s;
			unsigned first = p[11] % entries, count = p[7] % (entries - first + 1);
			memset(p + 4, 0, 8), p[7] = count, p[11] = first;
			for (unsigned m = first; m < first + count; m++) {
				unsigned char *q = b + 20 + at(b + 12) + 12 * m;
				unsigned place = (q[10] << 8 | q[11]) % bytes;
				q[8] = q[9] = 0, q[10] = place >> 8, q[11] = place;
			}
		}
		b[n - 1] = 0;
	}
	int bad = judge(b, n);
	if (uncompared("cat-outside", bad == 1) || uncompared("cat-unsorted", bad == 2)) return;
	if (pwrite(file, b, n, 0) != (ssize_t)n || ftruncate(file, n)) abort();
	errno = 7777;
	nl_catd c = catopen(name, 0);
	put_int("catopen", c != (nl_catd)-1), put_int("errno", errno);
	if (c == (nl_catd)-1) return;
	for (int s = set; s < set + 3; s++) for (int m = msg; m < msg + 3; m++) {
		errno = 7777;
		char *r = catgets(c, s, m, "default");
		put_text("catgets", r), put_int("errno", errno);
	}
	CALL("catclose", int, catclose(c));
}

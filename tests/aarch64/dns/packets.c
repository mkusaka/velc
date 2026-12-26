/* The parsers of <resolv.h> and <arpa/nameser.h> on malformed messages.
 * usage: packets            one digest for every block of cases
 *        packets FIRST LAST every case of that range by itself
 * Every message ends at a page without access, and so does every output. */
#define _GNU_SOURCE
#include <arpa/nameser.h>
#include <errno.h>
#include <resolv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>

enum { PAGE = 65536, BLOCK = 4096, LONGEST = 700 };
static unsigned char *in_end, *out_end;
static uint64_t digest = 1469598103934665603u, seed;
static unsigned long row, first = 0, last = -1ul;
static int single;

static unsigned rnd(unsigned n)
{
	seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
	return (seed >> 11) % n;
}
static void mix(const void *p, size_t n)
{
	const unsigned char *b = p;
	while (n--) digest = (digest ^ *b++) * 1099511628211u;
}
static void word(long x) { mix(&x, sizeof x); if (single) printf(" %ld", x); }
static int wanted(void) { return row >= first && row <= last; }
static void done(void)
{
	if (single || row % BLOCK == BLOCK - 1) printf("%s%lu %016lx\n", single ? " = " : "", row, digest);
	if (single) digest = 1469598103934665603u;
	row++;
}
static unsigned char *place(const unsigned char *m, size_t n) { return memcpy(in_end - n, m, n); }

/* All name functions at one position. */
static void names(const unsigned char *base, size_t n, size_t at, int space)
{
	int room = space < 0 ? 0 : space > 254 ? 254 : space;
	errno = 7; word(dn_skipname(base + at, base + n)); word(errno);
	for (int i = 0; i < 2; i++) {
		char *to = (char *)out_end - room;
		memset(to - 8, 0x5a, room + 8); errno = 7;
		word(i ? ns_name_uncompress(base, base + n, base + at, to, space) : dn_expand(base, base + n, base + at, to, space));
		word(errno); mix(to - 8, room + 8);
	}
}
/* The state of a message. Addresses become offsets. */
static void state(const ns_msg *h, const unsigned char *base)
{
#define AT(p) ((p) ? (long)((p) - base) : -9999)
	word(h->_id); word(h->_flags); word((int)h->_sect); word(h->_rrnum); word(AT(h->_msg_ptr)); word(AT(h->_msg)); word(AT(h->_eom));
	for (int i = 0; i < 4; i++) { word(h->_counts[i]); word(AT(h->_sections[i])); }
}
static void records(ns_msg *h, const unsigned char *base)
{
	ns_rr *rr = (ns_rr *)(out_end - sizeof *rr);
	for (int i = 0; i < 12; i++) {
		int section = rnd(24) ? rnd(4) : (int)rnd(9) - 2, which = rnd(3) ? -1 : (int)rnd(7) - 2;
		memset(rr, 0xa5, sizeof *rr); rr->rdata = base; errno = 7;
		word(ns_parserr(h, section, which, rr)); word(errno);
		mix(rr->name, sizeof rr->name); word(rr->type); word(rr->rr_class); word(rr->ttl); word(rr->rdlength); word(AT(rr->rdata));
		state(h, base);
	}
}
static size_t put_name(unsigned char *m, size_t at)
{
	for (int labels = rnd(5); labels--; ) {
		int n = rnd(8) ? 1 + rnd(9) : 1 + rnd(63);
		m[at++] = n;
		while (n--) m[at++] = rnd(30) ? 'a' + rnd(26) : rnd(256);
	}
	if (rnd(2)) { unsigned to = rnd(3) ? rnd(at + 3) : rnd(16384); m[at++] = 0xc0 | to >> 8; m[at++] = to; }
	else m[at++] = 0;
	return at;
}
/* A message that is well formed but for its pointers. */
static size_t build(unsigned char *m, size_t start[4])
{
	size_t at = 12;
	for (int i = 0; i < 12; i++) m[i] = rnd(256);
	for (int s = 0; s < 4; s++) {
		int count = rnd(s ? 3 : 2);
		m[4 + 2 * s] = 0; m[5 + 2 * s] = count; start[s] = at;
		while (count-- && at < LONGEST) {
			at = put_name(m, at);
			for (int i = 0; i < 4; i++) m[at++] = rnd(4);
			if (!s) continue;
			int n = rnd(20);
			for (int i = 0; i < 4; i++) m[at++] = rnd(256);
			m[at++] = 0; m[at++] = n;
			while (n--) m[at++] = rnd(256);
		}
	}
	return at;
}

int main(int argc, char **argv)
{
	static const unsigned char bytes[] = {0, 1, 2, 3, 63, 64, 127, 128, 191, 192, 193, 255};
	static const int spaces[] = {-1, 0, 1, 2, 3, 4, 253, 254, 255, 256, 1025};
	if (argc == 3) { single = 1; first = strtoul(argv[1], 0, 10); last = strtoul(argv[2], 0, 10); }
	in_end = mmap(0, 4 * PAGE, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	if (in_end == MAP_FAILED || mprotect(in_end, PAGE, 3) || mprotect(in_end + 2 * PAGE, PAGE, 3)) return 2;
	in_end += PAGE; out_end = in_end + 2 * PAGE;
	unsigned char m[8 * LONGEST];
	/* Every short message of the bytes that decide something. */
	for (int n = 0; n <= 5; n++) {
		long all = 1; for (int i = 0; i < n; i++) all *= sizeof bytes;
		for (long c = 0; c < all; c++) {
			long x = c; for (int i = 0; i < n; i++, x /= sizeof bytes) m[i] = bytes[x % sizeof bytes];
			if (wanted()) { unsigned char *base = place(m, n); for (int at = 0; at <= n; at++) names(base, n, at, spaces[(c + at) % 11]); }
			done();
		}
	}
	/* Chains of pointers, loops of every length and names of the longest size. */
	for (int n = 2; n < 600; n++) for (int kind = 0; kind < 6; kind++) {
		seed = 88172645463325252u + row;
		for (int i = 0; i < n; i++) {
			int to = kind == 0 ? i + 2 : kind == 1 ? (i + 2) % n : kind == 2 ? 0 : kind == 3 ? i : n - 1;
			m[i] = i % 2 ? to - 1 : 0xc0 | to >> 8;
			if (kind == 5) m[i] = i % (n / 8 + 1) ? 'x' : n / 8 > 63 ? 63 : n / 8;
		}
		if (kind == 0 || kind == 5) m[n - 1] = 0;
		if (wanted()) { unsigned char *base = place(m, n); names(base, n, 0, 255); names(base, n, rnd(n), spaces[rnd(11)]); }
		done();
	}
	/* Damaged messages. */
	for (int c = 0; c < 400000; c++) {
		size_t start[4];
		seed = 88172645463325252u + row * 2654435761u; for (int i = 0; i < 4; i++) rnd(2);
		size_t n = build(m, start);
		for (int i = rnd(4); i--; ) switch (rnd(4)) {
		case 0: m[rnd(n)] = rnd(256); break;
		case 1: m[rnd(n)] = bytes[rnd(sizeof bytes)]; break;
		case 2: if (rnd(2)) n -= rnd(n > 40 ? 40 : n); break;
		case 3: if (rnd(4) == 0) { int s = rnd(4); m[4 + 2 * s] = rnd(3) ? 0 : 255; m[5 + 2 * s] = rnd(256); } break;
		}
		if (!n) n = 1;
		if (wanted()) {
			unsigned char *base = place(m, n);
			ns_msg h; memset(&h, 0, sizeof h); errno = 7;
			int ok = ns_initparse(base, n, &h);
			word(ok); word(errno); state(&h, base);
			names(base, n, rnd(n + 1), spaces[rnd(11)]);
			for (int s = 0; s < 4; s++) if (start[s] <= n) names(base, n, start[s], 1025);
			for (int i = 0; i < 6; i++) {
				size_t at = rnd(3) ? start[rnd(4)] : rnd(n + 1); if (at > n) at = n;
				errno = 7; word(ns_skiprr(base + at, base + n, rnd(5), rnd(9) ? (int)rnd(4) : rnd(2) ? 70000 : -1)); word(errno);
			}
			if (ok) {
				/* A handle over the damaged message that refers to it correctly. */
				memset(&h, 0, sizeof h); h._msg = base; h._eom = base + n; h._sect = ns_s_max; h._rrnum = -1;
				for (int s = 0; s < 4; s++) if (start[s] <= n) { h._counts[s] = rnd(5); h._sections[s] = h._counts[s] ? base + start[s] : 0; }
			}
			records(&h, base);
		}
		done();
	}
	/* The longest signed extent, and pointers that a caller may pass without a message. */
	size_t huge = 0x80000000u + 4096;
	unsigned char *z = mmap(0, huge, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
	if (z == MAP_FAILED) return 3;
	if (wanted()) {
		char d[4]; ns_msg h; memset(&h, 0, sizeof h);
#define R(x) do { errno = 7; word(x); word(errno); } while (0)
		R(ns_skiprr(z, z + huge, 0, 3)); R(ns_skiprr(z, z + huge, 1, 3)); R(ns_skiprr(z, z + huge, 1, 0));
		R(ns_skiprr(z + 9, z, 1, 0)); R(ns_skiprr(z + 9, z, 1, 1)); R(ns_skiprr(z, z, 0, 0)); R(ns_skiprr(0, 0, 0, 0)); R(ns_skiprr(0, 0, 0, 1));
		R(dn_skipname(z, z + huge)); R(dn_skipname(z + 9, z)); R(dn_skipname(0, 0));
		R(dn_expand(z, z + huge, z + huge - 1, d, 4)); R(dn_expand(z, z + huge, z + huge, d, 4)); R(dn_expand(0, 0, 0, d, 4)); R(dn_expand(0, 0, 0, 0, 0));
		R(ns_name_uncompress(z, z + 9, z, d, 0x100000001)); R(ns_name_uncompress(z, z + 9, z, d, 0x80000000));
		R(ns_initparse(z + 64, 0, &h)); state(&h, z + 64);
		R(ns_initparse(z + 64, 11, &h)); state(&h, z + 64);
		R(ns_initparse(z + 64, -5, &h)); state(&h, z + 64);
		R(ns_initparse(z, 12, &h)); state(&h, z);
		R(ns_parserr(&h, 0, 0, 0)); R(ns_parserr(&h, 4, 0, 0)); R(ns_parserr(&h, -1, 0, 0));
	}
	done();
	printf("cases %lu digest %016lx\n", row, digest);
}

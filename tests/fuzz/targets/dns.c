/* Parsers of DNS messages: what to call, two parameters, message */
#include <arpa/nameser.h>
#include <resolv.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\xc0", "\xc0\x0c", "\x01" "a", "\x03www", "\x3f", "\x40", "\x80", "\x07" "example\x03" "com", 0};
const size_t fuzz_max = 700;
void fuzz_setup(void) {}

void fuzz_one(void)
{
	unsigned what = byte() % 4, a = byte(), b = byte(), c = byte();
	size_t n = left();
	unsigned char *m = copy(rest(), n);
	size_t from = n ? (a | (what & 1 ? b << 8 : 0)) % (n + 1) : 0;
	if (what < 2) {
		static const int rooms[] = {0, 1, 2, 16, 64, 253, 254, 255, 256, 1025};
		int size = rooms[c % 10];
		char *to = room(size);
		CALL("dn_skipname", int, dn_skipname(m + from, m + n));
		CALL("dn_expand", int, dn_expand(m, m + n, m + from, to, size));
		put("name", to, size);
		char *again = room(size);
		CALL("uncompress", int, ns_name_uncompress(m, m + n, m + from, again, size));
		put("again", again, size);
		CALL("ns_skiprr", int, ns_skiprr(m + from, m + n, b % 4, c % 5));
		return;
	}
	ns_msg *h = room(sizeof *h);
	if (CALL("ns_initparse", int, ns_initparse(m, n, h))) return;
	put_int("id", ns_msg_id(*h));
	for (int s = 0; s < ns_s_max; s++) {
		put_int("count", ns_msg_count(*h, s));
		for (int i = -1; i < 4; i++) {
			int number = i < 0 ? -1 : what == 2 ? i : (a >> 2 * i & 3) - (b == 1);
			ns_rr *rr = room(sizeof *rr);
			if (CALL("ns_parserr", int, ns_parserr(h, s + (c == 9), number, rr))) break;
			put_text("rr.name", ns_rr_name(*rr));
			put_int("type", ns_rr_type(*rr)), put_int("class", ns_rr_class(*rr)), put_int("ttl", ns_rr_ttl(*rr));
			put_int("length", ns_rr_rdlen(*rr)), put_at("data", ns_rr_rdata(*rr), m);
		}
	}
}

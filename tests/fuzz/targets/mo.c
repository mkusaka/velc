/* Plural expressions and message files, as dcngettext uses them.
 * even first byte: number, expression; odd: key, 0, file */
#include "fuzz.h"
const char *__mo_lookup(const void *, size_t, const char *);
unsigned long __pleval(const char *, unsigned long);

const char *const fuzz_words[] = {"n", "n%10", "n==1", "!=", "&&", "||", "<=", ">=", "?", ":", "(", ")", "!", ";", "18446744073709551615", "\xde\x12\x04\x95", "\x95\x04\x12\xde",
	"n%10==1&&n%100!=11?0:n!=0?1:2;",
	/* two messages: "a" is "bc", "d" is "e" */
	"\1a", 0};
const size_t fuzz_max = 400;
void fuzz_setup(void) {}

static uint32_t number(const unsigned char *p, int swap)
{
	return swap ? p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3] : (uint32_t)p[3] << 24 | p[2] << 16 | p[1] << 8 | p[0];
}
void fuzz_one(void)
{
	if (!(byte() & 1)) {
		static const unsigned long numbers[] = {0, 1, 2, 11, 21, 100, 1ul << 32, -1ul};
		unsigned long n = numbers[byte() % 8];
		put_int("pleval", __pleval(text(rest(), left()), n));
		return;
	}
	size_t k = strnlen((const char *)rest(), left());
	char *key = text(part(k), k);
	if (left()) byte();
	size_t size = left();
	const unsigned char *b = rest();
	if (uncompared("mo-short", size < 20)) return;
	int swap = size >= 20 && number(b, 0) != 0x950412de;
	size_t n = size >= 20 ? number(b + 8, swap) : 0, o = size >= 20 ? number(b + 12, swap) : 0, t = size >= 20 ? number(b + 16, swap) : 0;
	if (uncompared("mo-empty", !n)) return;
	if (uncompared("mo-table", n < size / 4 && (o + 8 * n > size || t + 8 * n > size))) return;
	void *file = copy(b, size);
	put_at("lookup", __mo_lookup(file, size, key), file);
}

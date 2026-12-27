/* to, from, sizes of the first pieces, input; a name is a number of the table or 255, text, 0 */
#include <iconv.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"\x1b$B", "\x1b(B", "\x1b(J", "\x1b$@", "\xff\xfe", "\xfe\xff", "\x81\x30\x81\x30", "\x84\x31\xa4\x37", "\xa4\xa2", "\x82\xa0", "\x8f\xa2\xb7", "\xc3\xa9",
	"\xf0\x9f\x98\x80", "\xd8\x3d\xde\x00", "\xa1\xa1", "\xc8\xa4", "\x88\x62", "UTF-8", "UCS-2", "+AGE-", 0};
const size_t fuzz_max = 200;
void fuzz_setup(void) {}

static const char *const names[] = {"UTF-8", "UTF-16", "UTF-16LE", "UTF-16BE", "UTF-32", "UTF-32LE", "UTF-32BE", "UCS-2", "UCS-2BE", "UCS-2LE", "WCHAR_T", "US-ASCII", "ISO-8859-1", "ISO-8859-15",
	"KOI8-R", "KOI8-U", "CP1252", "CP1251", "CP437", "CP850", "CP866", "SHIFT_JIS", "EUC-JP", "ISO-2022-JP", "GB2312", "GBK", "GB18030", "BIG5", "BIG5-HKSCS", "EUC-KR", "CP949", "VISCII", "TIS-620", "", "UTF8", "latin1"};
static const char *name(void)
{
	unsigned i = byte();
	if (i != 255) return text(names[i % (sizeof names / sizeof *names)], 20);
	size_t n = strnlen((const char *)rest(), left());
	const char *s = text(part(n), n);
	if (left()) byte();
	return s;
}
/* ESC ( or ESC $ with a third byte that is no ASCII. */
static int odd_escape(const unsigned char *b, size_t n)
{
	for (size_t i = 0; i + 2 < n; i++) if (b[i] == 27 && (b[i + 1] == '(' || b[i + 1] == '$') && b[i + 2] > 127) return 1;
	return 0;
}
/* Names are compared without case and without what is no letter or digit. */
static int is(const char *s, const char *want)
{
	for (; *s; s++) {
		int c = *s >= 'A' && *s <= 'Z' ? *s + 32 : *s;
		if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9'))) continue;
		if (*want++ != c) return 0;
	}
	return !*want;
}
void fuzz_one(void)
{
	const char *to = name(), *from = name();
	size_t first = byte(), space = byte();
	size_t n = left();
	int four = 0;
	for (size_t i = 0; i + 1 < n; i++) four |= rest()[i] >= 0x81 && rest()[i + 1] >= '0' && rest()[i + 1] <= '9';
	if (uncompared("iconv-gb18030-four", four && is(from, "gb18030")) || uncompared("iconv-2022-escape", odd_escape(rest(), n) && is(from, "iso2022jp"))) return;
	errno = 7777;
	iconv_t d = iconv_open(to, from);
	put_int("open", d != (iconv_t)-1), put_int("errno", errno);
	if (d == (iconv_t)-1) return;
	char *in = copy(rest(), n), *at = in;
	size_t have = first < n ? first : n;
	/* A first call with less input and little space, a second with the rest, then the end. */
	for (int turn = 0; turn < 3; turn++) {
		size_t size = turn ? 4 * n + 16 : space % 64, out_left = size;
		if (turn == 1) have = in + n - at;
		char *out = room(size), *o = out;
		CALL("iconv", long, (long)iconv(d, turn == 2 ? 0 : &at, turn == 2 ? 0 : &have, &o, &out_left));
		put_at("in", at, in), put_int("in left", have), put_at("out", o, out), put_int("out left", out_left);
		put("output", out, size);
	}
	CALL("close", int, iconv_close(d));
}

/* Every character set of iconv: all bytes and pairs of bytes, all characters of
   the basic plane, output that does not fit, and input in pieces. A record is a
   hash of the results, errors, positions and bytes. */
#include "gaps.h"
#include <iconv.h>

static const char *const names[] = {
	"utf8", "char", "", "wchart", "ucs2be", "ucs2le", "utf16be", "utf16le", "ucs4be", "utf32be",
	"ucs4le", "utf32le", "ascii", "usascii", "iso646", "iso646us", "utf16", "ucs4", "utf32", "ucs2",
	"eucjp", "shiftjis", "sjis", "cp932", "iso2022jp", "gb18030", "gbk", "cp936", "windows936",
	"gb2312", "big5", "bigfive", "cp950", "big5hkscs", "euckr", "ksc5601", "ksx1001", "cp949",
	"ISO-8859-1", "Latin1", "ISO-8859-2", "ISO-8859-3", "ISO-8859-4", "ISO-8859-5", "ISO-8859-6",
	"ISO-8859-7", "ISO-8859-8", "ISO-8859-9", "ISO-8859-10", "ISO-8859-11", "TIS-620",
	"ISO-8859-12", "ISO-8859-13", "ISO-8859-14", "ISO-8859-15", "Latin-9", "ISO-8859-16",
	"windows-1250", "CP1250", "windows-1251", "CP1251", "windows-1252", "CP1252",
	"windows-1253", "CP1253", "windows-1254", "CP1254", "windows-1255", "CP1255",
	"windows-1256", "CP1256", "windows-1257", "CP1257", "windows-1258", "CP1258", "KOI8-R",
	"KOI8-U", "CP437", "CP850", "CP858", "CP866", "IBM1047", "CP1047",
	"EUC_JP", "ISO-2022-JP", "ISO-2022-KR", "GB-18030", "EUC-KR/", "Big 5", "cp1259", "cp94", "sjis{",
};
enum { N = sizeof names / sizeof *names };
static const iconv_t none = (iconv_t)-1;

static uint64_t h;
static void add(const void *p, size_t n)
{
	for (size_t i = 0; i < n; i++) h = (h ^ ((const unsigned char *)p)[i]) * 1099511628211u;
}
static size_t failures;
/* One call, of which everything but the values of the pointers counts. */
static size_t convert(iconv_t cd, const void *text, size_t n, size_t room)
{
	char out[64];
	memset(out, 0x55, sizeof out);
	char *from = (char *)text, *to = out;
	size_t left = n, space = room;
	errno = 0;
	size_t r = iconv(cd, &from, &left, &to, &space);
	size_t record[] = {r, errno, left, space, from - (char *)text, to - out};
	failures += r == -1;
	add(record, sizeof record);
	add(out, sizeof out);
	return r;
}
static void record(const char *what, const char *name)
{
	printf("%s %s %016llx failures %zu\n", what, name, (unsigned long long)h, failures);
	h = 14695981039346656037u;
	failures = 0;
}

static void decode(const char *name)
{
	iconv_t cd = iconv_open("wchar_t", name);
	if (cd == none) return;
	for (int a = 0; a < 256; a++) {
		unsigned char one = a;
		convert(cd, &one, 1, 32);
	}
	iconv_close(cd);
	for (int a = 0; a < 256; a++) {
		cd = iconv_open("wchar_t", name);
		for (int b = 0; b < 256; b++) {
			unsigned char two[] = {a, b};
			convert(cd, two, 2, 32);
		}
		iconv_close(cd);
	}
	record("decode", name);
}
static void encode(const char *name)
{
	iconv_t cd = iconv_open(name, "wchar_t");
	if (cd == none) return;
	for (int c = 0; c < 0x10000; c++) convert(cd, &c, 4, 32);
	for (int c = 0x10000; c < 0x110400; c += 251) convert(cd, &c, 4, 32);
	static const int some[] = {'A', '\\', '~', 0xa5, 0xe9, 0x203e, 0x3042, 0xff71, 0xffe5, 0x4e00, 0xac00, 0x1f600};
	for (int i = 0; i < 12; i++)
		for (int room = 0; room < 10; room++) convert(cd, some + i, 4, room);
	record("encode", name);
	iconv_close(cd);
}

static uint32_t seed = 7;
static unsigned next(unsigned n)
{
	seed = seed * 1103515245 + 12345;
	return (seed >> 16) % n;
}
/* Longer texts, given in pieces, with room for only a part of the result. */
static void pieces(const char *to, const char *name)
{
	static const char *const parts[] = {"\33(B", "\33(J", "\33(I", "\33$@", "\33$B", "\33$A", "\33(", "a\\~", "$\"0!", "\n"};
	for (int round = 0; round < 60; round++) {
		iconv_t cd = iconv_open(to, name);
		if (cd == none) return;
		unsigned char text[64];
		size_t n = 0, at = 0;
		while (n < 40) {
			if (next(2)) {
				const char *p = parts[next(10)];
				memcpy(text + n, p, strlen(p));
				n += strlen(p);
			} else text[n++] = next(4) ? 0x80 + next(128) : next(256);
		}
		while (at < n) {
			size_t piece = 1 + next(9);
			if (piece > n - at) piece = n - at;
			char out[64], *q = out, *p = (char *)text + at;
			size_t left = piece, room = next(24);
			errno = 0;
			size_t r = iconv(cd, &p, &left, &q, &room);
			size_t e = errno;
			add(&r, sizeof r), add(&e, sizeof e), add(out, q - out);
			size_t used = p - (char *)text - at;
			at += used ? used : 1;
			failures += r == -1;
		}
		iconv_close(cd);
	}
}

/* Other names of a set that is in the list, which only have to open. */
static int alias(const char *name)
{
	static const char list[] = " char usascii iso646 iso646us sjis cp932 cp936 windows936 bigfive cp950 "
		"big5hkscs ksc5601 ksx1001 cp949 ucs4be ucs4le Latin-9 cp1047 EUC_JP ISO-2022-JP GB-18030 ";
	char word[32];
	snprintf(word, sizeof word, " %s ", name);
	return !*name || !strncmp(name, "windows-", 8) || strstr(list, word);
}

int main(void)
{
	h = 14695981039346656037u;
	for (int i = 0; i < N; i++) {
		for (int way = 0; way < 2; way++) {
			errno = 0;
			iconv_t cd = way ? iconv_open(names[i], "utf8") : iconv_open("utf8", names[i]);
			printf("open %d %s = %s errno %d\n", way, names[i], cd == none ? "failure" : "ok", errno);
			if (cd != none) iconv_close(cd);
		}
	}
	for (int i = 0; i < N; i++) {
		if (alias(names[i])) continue;
		decode(names[i]);
		encode(names[i]);
	}
	static const char *const to[] = {"utf8", "ucs2", "cp1047", "iso88591", "cp1258", "sjis", "eucjp", "iso2022jp", "utf32le"};
	for (int i = 0; i < 9; i++)
		for (int j = 0; j < N; j++) {
			if (alias(names[j]) || !strcmp(names[j], "gb18030")) continue;
			pieces(to[i], names[j]);
			record(to[i], names[j]);
		}
	/* Four bytes. musl gives wrong characters after U+D7FF. */
	iconv_t cd = iconv_open("utf8", "gb18030");
	if (cd != none) {
		for (int n = 0; n < 33300; n += 13) {
			unsigned char four[] = {0x81 + n / 12600, 0x30 + n / 1260 % 10, 0x81 + n / 10 % 126, 0x30 + n % 10};
			convert(cd, four, 4, 32);
			convert(cd, four, 3, 32);
			four[next(4)] = next(256);
			if (four[0] < 0x83) convert(cd, four, 4, 32);
		}
		iconv_close(cd);
	}
	record("four", "gb18030");
	return 0;
}

/* flags, locale, pattern, 0, string */
#define _GNU_SOURCE
#include <fnmatch.h>
#include <locale.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"*", "?", "[", "]", "[!", "[^", "[]", "[:alpha:]", "[[:digit:]]", "[:", ":]", "[.", ".]", "[=", "=]", "[[.-.]]", "[a-z]", "\\", "/", ".", "/.", "**", "*/",
	"\xc3\xa9", "\xe2\x82\xac", "\xf0\x9f\x98\x80", "\xc3", "\xff", "[\xc3\xa9-\xe2\x82\xac]", "[[:upper:]]", "[[:nosuch:]]", 0};
const size_t fuzz_max = 256;
void fuzz_setup(void) {}

void fuzz_one(void)
{
	static int before = -1;
	int flags = byte(), utf = byte() & 1;
	size_t n = strnlen((const char *)rest(), left());
	const unsigned char *pattern = part(n);
	if (left()) byte();
	if (utf != before) setlocale(LC_ALL, utf ? "C.UTF-8" : "C"), before = utf;
	if (uncompared("fnmatch-path-invalid", flags & FNM_PATHNAME && utf && !all_characters(pattern, n))) return;
	char *p = text(pattern, n), *s = text(rest(), left());
	/* Twice with one input: bits that are no flag must not matter either. */
	CALL("fnmatch", int, fnmatch(p, s, flags & 31));
	CALL("fnmatch, all flags", int, fnmatch(p, s, flags));
}

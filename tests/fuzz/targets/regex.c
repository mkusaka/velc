/* cflags, eflags, locale, number of matches, pattern, 0, subject */
#include <locale.h>
#include <regex.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"(", ")", "\\(", "\\)", "|", "\\|", "*", "+", "?", "\\+", "\\?", "{", "}", "\\{", "\\}", "{2,3}", "{0}", "{,2}", "{1,}", "[", "]", "[^", "[]", "[^]", "[a-z]", "[[:alpha:]]", "[[:^",
	"[[.a.]]", "[[=a=]]", ".", "^", "$", "\\1", "\\2", "\\9", "(a|ab)(c|bcd)(d*)", "\\w", "\\W", "\\s", "\\S", "\\d", "\\D", "\\b", "\\B", "\\<", "\\>", "\\t", "\\n", "\\x41", "\\x{e9}", "\\Q", "\\E", "()", "(|a)*",
	"\xc3\xa9", "\xe2\x82\xac", "\xc3", "\xff", "\n", 0};
const size_t fuzz_max = 200;
void fuzz_setup(void) {}

enum { MATCHES = 8 };
/* An upper bound of the number of copies that repeats make, or a large number. */
static unsigned long copies(const unsigned char *p, size_t n)
{
	unsigned long product = 1;
	for (size_t i = 0; i < n; i++) if (p[i] == '{') {
		unsigned long most = 1, value = 0;
		for (i++; i < n && (p[i] == ',' || (p[i] >= '0' && p[i] <= '9')); i++) {
			value = p[i] == ',' ? 0 : value * 10 + p[i] - '0';
			if (value > 255) value = 255;
			if (value > most) most = value;
		}
		i--;
		product *= most;
		if (product > 1u << 20) return product;
	}
	/* x+ is x x*, so each further operator on the same thing can double it. */
	for (size_t i = 1; i < n; i++)
		if ((p[i] == '+' || p[i] == '*' || p[i] == '?') && memchr("+*?\\)}", p[i - 1], 6) && product <= 1u << 20) product *= 2;
	return product * n;
}

void fuzz_one(void)
{
	static int before = -1;
	int cflags = byte() & 15, eflags = byte() & 3, utf = byte() & 1;
	size_t count = byte() % (MATCHES + 1), n = strnlen((const char *)rest(), left());
	const unsigned char *pattern = part(n);
	if (left()) byte();
	if (utf != before) setlocale(LC_ALL, utf ? "C.UTF-8" : "C"), before = utf;
	if (undefined("regex-size", copies(pattern, n) > 3000)) return;
	char *p = text(pattern, n);
	regex_t re;
	memset(&re, 0x55, sizeof re);
	int status = CALL("regcomp", int, regcomp(&re, p, cflags));
	if (!status) {
		put_int("re_nsub", re.re_nsub);
		int back = 0;
		for (size_t i = 0; i + 1 < n; i++) back |= pattern[i] == '\\' && pattern[i + 1] >= '1' && pattern[i + 1] <= '9';
		if (undefined("regex-backtracking", back && left() > 24)) goto out;
		char *s = text(rest(), left());
		regmatch_t *m = room(count * sizeof *m);
		status = CALL("regexec", int, regexec(&re, s, count, m, eflags));
		put("matches", m, count * sizeof *m);
out:
		regfree(&re);
	}
	char *message = room(20);
	put_int("regerror", regerror(status, &re, message, 20));
	put("message", message, 20);
}

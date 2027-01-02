/* cflags, eflags, locale, number of matches, pattern, 0, subject */
#include <locale.h>
#include <regex.h>
#include "fuzz.h"
#include "../../regex-bytes/ascii.h"
#include "../../regex-bytes/later.h"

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

/* How many items of a bracket have the same byte, at most, if each class has it. Moves *at from
 * the [ to the ]. */
static size_t alike(const unsigned char *p, size_t n, size_t *at)
{
	size_t count[256] = {0}, most = 0, classes = 0, i = *at + 1;
	i += i < n && p[i] == '^';
	for (size_t from = i; i < n && (p[i] != ']' || i == from); i++) {
		if (p[i] == '[' && i + 1 < n && p[i + 1] == ':') {
			for (classes++; i < n && p[i] != ']'; i++);
			continue;
		}
		unsigned low = p[i], high = low;
		if (i + 2 < n && p[i + 1] == '-' && p[i + 2] != ']') high = p[i += 2];
		for (unsigned c = low; c <= high; c++) if (++count[c] > most) most = count[c];
	}
	*at = i;
	return most + classes;
}

/* Whether a back reference stands before the end of the group that it names while something is
 * repeated, or two of them are repeated, each itself or with a group around it. */
static int refers_without_end(const unsigned char *p, size_t n, int cflags)
{
	enum { DEEP = 200 };
	int extended = !!(cflags & REG_EXTENDED), early = 0, repeat = 0;
	unsigned char closed[DEEP + 1] = {0};
	size_t name[DEEP], from[DEEP], depth = 0, groups = 0, once = 0, again = 0;
	for (size_t i = 0, start = 0; i < n; i++) {
		/* `once` references are not repeated so far, and the item that a repeat follows has those from `start`. */
		int plain = p[i] != '\\' || i + 1 == n;
		i += !plain;
		if (p[i] == '*' ? plain : p[i] && strchr("+?{", p[i]) && plain == extended) {
			repeat = 1, again += once - start, once = start;
			continue;
		}
		start = once;
		if (p[i] == '(' && plain == extended && depth < DEEP) from[depth] = once, name[depth++] = ++groups;
		if (p[i] == ')' && plain == extended && depth) start = from[--depth], closed[name[depth]] = 1;
		if (!plain && p[i] >= '1' && p[i] <= '9') once++, early |= !closed[p[i] - '0'];
	}
	return (early && repeat) || again > 1;
}

/* Two kinds of expressions for which the subject has to be shorter than bearable() says.
 * If something is repeated and a reference stands ahead of the end of its group, each round changes
 * what the next one can match, so the time grows by a factor for each character, and the factor by
 * the number of repeats. Seconds of regexec on x86-64, both libraries on the same machine; "never"
 * is no end within 60 seconds, already for the shortest subject that was tried (M99). musl takes
 * memory all that time: with a limit of 2 GB it has all of it after 1.5 to 4 seconds and gives
 * REG_ESPACE. velc stays at 128 KB (AArch64).
 *   expression                  characters  velc          musl
 *   \(\(\2aa\)aa\|a\)**$        11 / 12     0.04 / 0.94   0.03 / 0.52
 *   \(\(\2*\)*a\)*              5 / 10      0.0003 / 0.3  never
 *   \(\(\2*\)*a\)**             5 / 7       0.08 / 16     never
 *   \(\(\2*\)*a\)***            4 / 5       0.09 / 2.9    never
 *   \(\2\(\|\)\|\w\)**\1*      5 / 7       0.01 / 2.4    never from 2 characters on
 * With a self-reference and two grouped .* siblings, 2 bytes took 0.011–0.020 s, but
 * 3 did not end within 4 s on either CPU (53269914385). A required final literal in
 * the repeated group moved the cliff to 4 bytes. With three stacked stars after a
 * self-referencing group, even 1 byte took 1.55–2.81 s. For the slow inputs musl ran
 * out of memory under a 1 GiB cap rather than returning a match result. */
static size_t changes_itself(const unsigned char *p, size_t n, int cflags)
{
	int extended = !!(cflags & REG_EXTENDED), early = 0, repeats = 0, references = 0;
	unsigned char closed[201] = {0};
	struct group { size_t name, body, dots; int self, alternative; } open[200];
	size_t depth = 0, groups = 0, limit = 24, bracket = 0;
	int literal = 0;
	for (size_t i = 0; i < n; i++) {
		int plain = p[i] != '\\' || i + 1 == n;
		size_t token = i;
		i += !plain;
		repeats += p[i] == '*' ? plain : (p[i] == '+' || p[i] == '{') && plain == extended;
		if (plain && p[i] == '[' && i >= bracket) {
			bracket = i;
			alike(p, n, &bracket);
			bracket++;
		}
		if (i >= bracket && p[i] == '(' && plain == extended && depth < 200)
			open[depth++] = (struct group){++groups, i + 1, 0, 0, 0};
		if (i >= bracket && p[i] == ')' && plain == extended && depth) {
			struct group g = open[--depth];
			closed[g.name] = 1;
			if (g.self && i + 1 < n && p[i + 1] == '*') {
				repeats += g.dots;
				if (i + 3 < n && p[i + 2] == '*' && p[i + 3] == '*') limit = 0;
				else if (g.dots >= 2) {
					size_t bound = 2 + (literal && !g.alternative);
					if (bound < limit) limit = bound;
				}
			}
			if (depth) {
				int dot = token == g.body + 2 && p[g.body] == '.' && p[g.body + 1] == '*';
				open[depth - 1].dots += g.dots + dot;
				open[depth - 1].self |= g.self;
			}
		}
		if (i >= bracket && depth && p[i] == '|' && plain == extended) open[depth - 1].alternative = 1;
		if (!plain && p[i] >= '1' && p[i] <= '9') {
			size_t name = p[i] - '0';
			references++, early |= !closed[name];
			if (i >= bracket && depth && name <= groups && !closed[name]) open[depth - 1].self = 1;
		}
		literal = plain && i >= bracket && ((p[i] >= 'a' && p[i] <= 'z') || (p[i] >= 'A' && p[i] <= 'Z') || (p[i] >= '0' && p[i] <= '9'));
	}
	if (!early || !repeats) return 24;
	size_t bound = repeats > 6 ? 3 : repeats > 4 ? 4 : repeats > 2 || references > 1 ? 5 : 10;
	return limit < bound ? limit : bound;
}
/* With REG_ICASE a range has a transition for each letter in it, so one that goes to a character
 * above 127 has more than a thousand, and each step looks at all of them. Seconds as above for
 * \([1-\xff]*[a-\xff]*\)*x\1$: 0.77 in velc and 0.75 in musl for 3 characters, 6.6 in both for 4. */
static int has_all_letters(const unsigned char *p, size_t n, int cflags)
{
	int repeat = 0;
	for (size_t i = 0; i < n; i++) repeat |= p[i] && strchr("*+?{", p[i]);
	for (size_t i = 0; repeat && cflags & REG_ICASE && i + 2 < n; i++)
		if (p[i] == '[') for (i++; i + 1 < n && p[i] != ']'; i++) if (p[i] == '-' && p[i + 1] > 127) return 1;
	return 0;
}

/* How long a subject may be for a pattern with back references. Both matchers try every way through
 * it: about k to the power of the length if a group is repeated that has a repeat or an alternative.
 * With REG_ICASE a bracket is one transition for each letter besides that for its range, and
 * without it one for each item, also for the same character. */
static size_t bearable(const unsigned char *p, size_t n, int cflags)
{
	int extended = !!(cflags & REG_EXTENDED), brackets = 0;
	size_t repeats = 0, nested = 0, bars = 0, length = 0, same = 1;
	/* In a basic expression these operators and ends have a backslash. */
	for (size_t i = 0, end = 0; i < n; i++) {
		int plain = p[i] != '\\' || i + 1 == n;
		i += !plain;
		int repeat = p[i] == '*' ? plain : p[i] && strchr("+?{", p[i]) && plain == extended;
		repeats += repeat, nested += repeat && end;
		end = repeat || ((p[i] == ')' || p[i] == '}') && plain == extended);
		bars += p[i] == '|' && plain == extended, brackets |= p[i] == '[' && plain;
	}
	for (size_t i = 0; repeats && i < n; i++) if (p[i] == '[') {
		size_t items = alike(p, n, &i);
		if (items > same) same = items;
	}
	brackets = brackets && repeats && cflags & REG_ICASE;
	if (!nested && !brackets && same == 1) return 24;
	size_t k = repeats > 2 ? repeats + 1 : 2;
	if (k < bars + 1) k = bars + 1;
	if (brackets && k < 4) k = 4;
	if (same > 1) k = nested ? k * same : k > same + 1 ? k : same + 1;
	for (unsigned long steps = k; steps <= 1u << 20 && length < 24; steps *= k) length++;
	return length;
}

/* What musl should say: see later.h. */
static int answer(const regex_t *re, const char *p, const char *s, size_t count, regmatch_t *m, int cflags, int eflags, int back)
{
	int status = regexec(re, s, count, m, eflags);
	if (!instead("regex-later", back && status == REG_NOMATCH)) return status;
	if (later_known(p, s)) return later_search(re, s, count, m, cflags, eflags);
	wchar_t c;
	int n;
	/* Without a match one of the starts comes to an invalid character. */
	while ((n = mbtowc(&c, s, MB_CUR_MAX)) > 0) s += n;
	return status;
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
		if (undefined("regex-backtracking", back && left() > bearable(pattern, n, cflags))) goto out;
		if (undefined("regex-changes-itself", back && left() > changes_itself(pattern, n, cflags))
			|| undefined("regex-all-letters", back && left() > 3 && has_all_letters(pattern, n, cflags))) goto out;
		int high = 0;
		for (size_t i = 0; i < left(); i++) high |= rest()[i] > 127;
		static struct ascii other;
		int wide = back && utf && high;
		char *s = text(rest(), left());
		int found = wide && ascii_search(&other, p, s, cflags);
		if (uncompared("regex-wide-reference", wide && !found)) goto out;
		int replaced = instead("regex-wide", wide);
		if (replaced) {
			regfree(&re);
			if (regcomp(&re, other.pattern, cflags)) { put_text("no expression", other.pattern); return; }
			s = text(other.subject, strlen(other.subject));
		}
		regmatch_t *m = room(count * sizeof *m);
		endless("regex-endless", back && refers_without_end(pattern, n, cflags));
		status = CALL("regexec", int, answer(&re, replaced ? other.pattern : p, s, count, m, cflags, eflags, back));
		int offsets = count && !(cflags & REG_NOSUB);
		if (uncompared("regex-later-unknown", back && !status && !(offsets && !m->rm_so) && !later_known(p, s))) goto out;
		if (replaced && !status && !(cflags & REG_NOSUB)) for (size_t i = 0; i < count; i++) {
			if (m[i].rm_so >= 0) m[i].rm_so = other.at[m[i].rm_so];
			if (m[i].rm_eo >= 0) m[i].rm_eo = other.at[m[i].rm_eo];
		}
		put("matches", m, count * sizeof *m);
out:
		regfree(&re);
	}
	char *message = room(20);
	put_int("regerror", regerror(status, &re, message, 20));
	put("message", message, 20);
}

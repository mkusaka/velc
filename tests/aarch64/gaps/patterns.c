/* fnmatch, regcomp and regexec on every short pattern over an alphabet of the
   characters that mean something. One line is a digest of all patterns with the
   same first two characters; "patterns NAME PREFIX" prints each of them. */
#include "gaps.h"
#include <fnmatch.h>
#include <locale.h>
#include <regex.h>
#include <stdlib.h>
#include "../../regex-bytes/wide.h"
#include "../../regex-bytes/later.h"

static const char *only, *prefix;
static unsigned long long sum;
static long cases;

static void note(const char *kind, int flags, const char *pattern, const char *text, const long *r, int n)
{
	for (int i = 0; i < n; i++) sum = (sum ^ (unsigned long)r[i]) * 1099511628211ull;
	cases++;
	if (!only || strncmp(pattern, prefix, strlen(prefix))) return;
	printf("%s %d <%s> <%s>:", kind, flags, pattern, text);
	for (int i = 0; i < n; i++) printf(" %ld", r[i]);
	puts("");
}

static const char *const texts[] = {"", "a", "b", "-", "[", "]", "ab", "ba", "a/b", ".a", "a/.b", "/", "[a]", "\\", ":", "A", "\xc3\xa9", "a\xff", "\xff" "b"};
enum { TEXTS = sizeof texts / sizeof *texts };

static void names(const char *p)
{
	static const int flags[] = {0, FNM_NOESCAPE, FNM_PATHNAME, FNM_PERIOD, FNM_LEADING_DIR, FNM_CASEFOLD, FNM_PATHNAME | FNM_LEADING_DIR | FNM_PERIOD};
	/* With FNM_PATHNAME musl never returns on an invalid sequence in the pattern. */
	int broken = mbstowcs(0, p, 0) == (size_t)-1;
	for (unsigned f = 0; f < sizeof flags / sizeof *flags; f++)
		for (int i = 0; i < TEXTS && !(broken && flags[f] & FNM_PATHNAME); i++)
			note("fnmatch", flags[f], p, texts[i], (long[]){fnmatch(p, texts[i], flags[f])}, 1);
}

static void expressions(const char *p)
{
	for (int flags = 0; flags < 8; flags++) {
		regex_t re = {0};
		long r[9] = {regcomp(&re, p, flags)};
		r[1] = r[0] ? 0 : re.re_nsub;
		note("regcomp", flags, p, "", r, 2);
		if (r[0]) continue;
		for (int i = 0; i < TEXTS; i++) {
			/* musl is wrong here with a reference (M98); tests/aarch64/regex judges velc there. */
			if (strstr(p, "\\1") && MB_CUR_MAX > 1 && *texts[i] == '\xc3') continue;
			if (has_reference(p) && !later_known(p, texts[i])) continue;
			regmatch_t m[4];
			memset(m, 0x55, sizeof m);
			r[0] = full_search(&re, p, texts[i], 4, m, flags, 0);
			for (int j = 0; j < 4; j++) r[1 + 2 * j] = r[0] ? 0 : m[j].rm_so, r[2 + 2 * j] = r[0] ? 0 : m[j].rm_eo;
			note("regexec", flags, p, texts[i], r, 9);
		}
		regfree(&re);
	}
}

/* Every pattern of up to LENGTH letters that begins with BASE. */
static void sweep(const char *name, void (*each)(const char *), const char *base, const char *letters, int length)
{
	int n = strlen(letters), at = strlen(base);
	char p[32], first[3];
	if (only && strcmp(only, name)) return;
	strcpy(p, base);
	for (int a = -1; a < n; a++)
		for (int b = a < 0 ? n - 1 : -1; b < n; b++) {
			int digit[16] = {a, b};
			memset(digit + 2, -1, sizeof digit - 2 * sizeof *digit);
			sum = cases = 0;
			for (;;) {
				int k = 0;
				for (; k < length && digit[k] >= 0; k++) p[at + k] = letters[digit[k]];
				p[at + k] = 0;
				each(p);
				if (a < 0 || b < 0) break;
				/* The next pattern: longer, or the next last letter. */
				if (k < length) digit[k] = 0;
				else {
					while (k > 2 && digit[k - 1] == n - 1) digit[--k] = -1;
					if (k == 2) break;
					digit[k - 1]++;
				}
			}
			first[0] = a < 0 ? 0 : letters[a], first[1] = a < 0 || b < 0 ? 0 : letters[b], first[2] = 0;
			if (!only) printf("%s %s <%s%s>: %ld cases %016llx\n", setlocale(LC_CTYPE, 0), name, base, first, cases, sum);
		}
}

int main(int argc, char **argv)
{
	if (argc > 2) only = argv[1], prefix = argv[2];
	for (int utf = 0; utf < 2; utf++) {
		setlocale(LC_ALL, utf ? "C.UTF-8" : "C");
		sweep("names", names, "", "ab*?[]!-\\/.", 4);
		sweep("sets", names, "[", "a[]:=-!b", 6);
		sweep("wide", names, "", "a*[]-\xc3\xa9", 5);
		sweep("expressions", expressions, "", "ab\\()*{1,}|^$[]-.+?", 3);
		sweep("groups", expressions, "", "a\\()*|1^$", 4);
		sweep("lists", expressions, "[", "a-]^[:=b", 5);
		sweep("counts", expressions, "a{", "012,}\\", 4);
		sweep("counts", expressions, "a\\{", "012,}\\", 4);
		sweep("codes", expressions, "\\x", "16{}fFg", 4);
	}
	static const char *const more[] = {
		"[[::]a]", "[[:alpha:]]", "[[:nothing:]a]", "[[:alpha:]-z]", "[a-[:alpha:]]", "[![:digit:]]", "[[:upper:]]", "[[.a.]b]", "[[=a=]b]",
		"[[:abcdefghijklmn:]]", "[[:abcdefghijklmno:]]", "[[:abcdefghijklmnop:]b]", "[a-\xc3\xa9]", "[\xc3\xa9-a]b", "[!a-\xc3\xa9]", "*[!a]*", "*?*?b", "\\", "a\\",
		"\\w", "\\W", "\\s", "\\S", "\\d", "\\D", "\\t\\n\\r\\f\\a\\e", "\\ba", "a\\b", "\\Ba", "\\<a", "a\\>", "\\x{10ffff}", "\\x{110000}", "\\x{0000061}", "\\x{00000061}",
		"\\(a\\)\\2", "\\(a*\\)\\1\\{2\\}", "a{255}", "a{256}", "a{1,256}", "a{0000000001}", "[[:alpha:]", "[[:alpha", "(a){0}b", "((a){0}|b)", "[]-a]", "[]]", "[^]]", "[a-]", "[a-z--@]", "[%--]", "[%---]",
	};
	for (int utf = 0; utf < 2 && !only; utf++) {
		setlocale(LC_ALL, utf ? "C.UTF-8" : "C");
		for (unsigned i = 0; i < sizeof more / sizeof *more; i++) {
			sum = cases = 0;
			names(more[i]);
			expressions(more[i]);
			printf("%s %s: %ld cases %016llx\n", utf ? "utf-8" : "C", more[i], cases, sum);
		}
	}
	if (!only) wide();
	return 0;
}

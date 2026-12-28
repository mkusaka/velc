/* With a back reference, musl 1.2.6 gives up all later starts if the last path that it
 * tried stopped at the end of the subject (regexec.c, M100), so REG_NOMATCH may be wrong.
 * later_search asks musl for the later starts one by one: a match of the text from there
 * is what the search would have found. That needs an expression that does not look at the
 * characters before, but ^ is no trouble, since REG_NOTBOL can say what is there. */
#include <regex.h>
#include <stdlib.h>
#include <string.h>

static __attribute__((unused)) int has_reference(const char *p)
{
	for (; *p && p[1]; p++) if (*p == '\\' && p[1] >= '1' && p[1] <= '9') return 1;
	return 0;
}
/* Whether the suffixes can answer. A search ends at an invalid character as soon as one path
 * reads it, and the suffixes do not show whether an earlier start did. */
static int later_known(const char *p, const char *s)
{
	int n;
	wchar_t c;
	for (; *p && p[1]; p++) if (*p == '\\' && strchr("<>bB", p[1])) return 0;
	for (; *s; s += n) if ((n = mbtowc(&c, s, MB_CUR_MAX)) <= 0) return 0;
	return 1;
}
static int later_search(const regex_t *re, const char *s, size_t count, regmatch_t *m, int cflags, int eflags)
{
	wchar_t c;
	for (const char *p = s; *p;) {
		p += mbtowc(&c, p, MB_CUR_MAX);
		int line = cflags & REG_NEWLINE && p[-1] == '\n';
		if (regexec(re, p, count, m, line ? eflags & ~REG_NOTBOL : eflags | REG_NOTBOL)) continue;
		for (size_t i = 0; !(cflags & REG_NOSUB) && i < count; i++) {
			if (m[i].rm_so >= 0) m[i].rm_so += p - s;
			if (m[i].rm_eo >= 0) m[i].rm_eo += p - s;
		}
		return 0;
	}
	return REG_NOMATCH;
}

/* For a program that does not know its library. tests/musl-bugs shows that velc does not give up. */
static __attribute__((unused)) int full_search(const regex_t *re, const char *pattern, const char *s, size_t count, regmatch_t *m, int cflags, int eflags)
{
	static int gives_up = -1;
	if (gives_up < 0) {
		regex_t r;
		gives_up = !regcomp(&r, "\\(.\\+\\)\\1", 0) && regexec(&r, "abb", 0, 0, 0) == REG_NOMATCH;
		regfree(&r);
	}
	int status = regexec(re, s, count, m, eflags);
	if (status == REG_NOMATCH && gives_up && has_reference(pattern) && later_known(pattern, s))
		status = later_search(re, s, count, m, cflags, eflags);
	return status;
}

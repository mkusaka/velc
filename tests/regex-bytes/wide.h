/* Back references next to characters of more than one byte, in C.UTF-8. musl is right here,
 * because the character ahead at each reference has one byte or is the end. With another one
 * ahead musl is often wrong (M41, M98); tests/musl-bugs has such cases, and ascii.h a judge.
 * Used by tests/regex-bytes/fixture.c (x86-64) and tests/aarch64/gaps/patterns.c. */
static const struct { const char *pattern, *text; int all[2], group[2]; } wide_references[] = {
	/* before the group */
	{"\xc3\xa9\\(a\\)\\1", "\xc3\xa9" "aa", {0, 4}, {2, 3}},
	{"^\xe6\x9d\xb1\\(a*\\)b\\1$", "\xe6\x9d\xb1" "aabaa", {0, 8}, {3, 5}},
	{"\xc3\xa9\\(a\\)\\1", "\xc3\xa9" "ab", {-1, -1}, {-1, -1}},
	/* inside the group */
	{"\\(a\xc3\xa9\\)\\1", "a\xc3\xa9" "a\xc3\xa9", {0, 6}, {0, 3}},
	{"\\(a\xc3\xa9\\)b\\1", "a\xc3\xa9" "ba\xc3\xa9", {0, 7}, {0, 3}},
	{"\\(a\xc3\xa9\\)b\\1", "a\xc3\xa9" "ba\xc3\xa8", {-1, -1}, {-1, -1}},
	{"\\(a\xf0\x9d\x84\x9e" "b\\)\\1\\1", "a\xf0\x9d\x84\x9e" "ba\xf0\x9d\x84\x9e" "ba\xf0\x9d\x84\x9e" "b", {0, 18}, {0, 6}},
	/* between the group and the reference */
	{"\\(a\\)\xc3\xa9\\1", "a\xc3\xa9" "a", {0, 4}, {0, 1}},
	{"\\(ab\\)\xe6\x9d\xb1\xe4\xba\xac\\1c", "ab\xe6\x9d\xb1\xe4\xba\xac" "abc", {0, 11}, {0, 2}},
	{"\\(b*\\)\xc3\xa9\\1$", "\xc3\xa9", {0, 2}, {0, 0}},
	/* behind the reference */
	{"\\(a\\)\\1\xc3\xa9", "aa\xc3\xa9", {0, 4}, {0, 1}},
	/* A byte that is no character ends the search, also behind a match. */
	{"\\(a\\)\\1", "aa\xff", {-1, -1}, {-1, -1}},
	{"\\(a\\)b\\1", "\xff" "aba", {-1, -1}, {-1, -1}},
};

/* Prints each result, and "wrong" if it is not the one above. Returns how many are. */
static int wide(void)
{
	int bad = 0;
	for (unsigned i = 0; i < sizeof wide_references / sizeof *wide_references; i++) {
		regex_t re;
		regmatch_t m[2] = {{-1, -1}, {-1, -1}};
		const int *all = wide_references[i].all, *group = wide_references[i].group;
		if (regcomp(&re, wide_references[i].pattern, 0)) { printf("wide %u: no expression\n", i), bad++; continue; }
		int status = regexec(&re, wide_references[i].text, 2, m, 0);
		regfree(&re);
		if (status) m[0].rm_so = m[0].rm_eo = m[1].rm_so = m[1].rm_eo = -1;
		int right = m[0].rm_so == all[0] && m[0].rm_eo == all[1] && m[1].rm_so == group[0] && m[1].rm_eo == group[1];
		printf("wide %u: %d %d-%d %d-%d %s\n", i, status, (int)m[0].rm_so, (int)m[0].rm_eo, (int)m[1].rm_so, (int)m[1].rm_eo, right ? "right" : "wrong");
		bad += !right;
	}
	return bad;
}

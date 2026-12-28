/* What musl reads of a TZ string without a check; targets tz and tzif */
/* 0: fine, 1: a month that does not exist, 2: the string ends inside of a rule */
static int digits_of(const char **s) { int n = 0; while (**s >= '0' && **s <= '9') (*s)++, n++; return n; }
static int judge(const char *s)
{
	int commas = 0;
	for (; *s; s++) {
		commas += *s == ',';
		if (commas && *s == 'M') {
			const char *p = s + 1;
			/* Digits only, as getint reads them: "M 1" is month 0. */
			unsigned m = 0;
			for (const char *q = p; *q >= '0' && *q <= '9'; q++) m = m * 10 + *q - '0';
			if (m < 1 || m > 12) return 1;
			if (digits_of(&p), !*p++) return 2;
			if (digits_of(&p), !*p++) return 2;
		}
	}
	return 0;
}
/* Whether a name begins with < and has no >. In TZ it ends with the string. The last line of a
 * file has a newline and no 0 behind it, and musl reads on. */
static inline int open_name(const char *s)
{
	for (int name = 0; name < 2; name++) {
		if (*s == '<') {
			if (!(s = strchr(s, '>'))) return 1;
			s++;
		} else while ((*s | 32) >= 'a' && (*s | 32) <= 'z') s++;
		s += *s == '-' || *s == '+';
		digits_of(&s);
		for (int part = 0; part < 2 && *s == ':'; part++) s++, digits_of(&s);
	}
	return 0;
}

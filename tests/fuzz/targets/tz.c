/* TZ strings: a time (8 bytes), text */
#define _GNU_SOURCE
#include <stdlib.h>
#include <time.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"CET-1CEST,M3.5.0,M10.5.0/3", "<+03>-3", "<-0330>", "EST5EDT", ",M3.2.0/2:00:00", ",J60/25", ",0/-1", ",365/167", "UTC", "GMT", ":", "/", "/24", "-24:59:59", "167", "M12.5.6", 0};
const size_t fuzz_max = 90;
void fuzz_setup(void) {}

static void show(const struct tm *t)
{
	const int parts[] = {t->tm_sec, t->tm_min, t->tm_hour, t->tm_mday, t->tm_mon, t->tm_year, t->tm_wday, t->tm_yday, t->tm_isdst};
	put("tm", parts, sizeof parts), put_int("gmtoff", t->tm_gmtoff), put_text("zone", t->tm_zone);
}
/* 0: fine, 1: a number that does not fit, 2: a month that does not exist, 3: the string ends inside of a rule */
static int digits_of(const char **s) { int n = 0; while (**s >= '0' && **s <= '9') (*s)++, n++; return n; }
static int judge(const char *s)
{
	int digits = 0, commas = 0;
	for (; *s; s++) {
		digits = *s >= '0' && *s <= '9' ? digits + 1 : 0;
		commas += *s == ',';
		/* 24 * 60 * 60 times seven digits is above INT_MAX already. */
		if (digits > 4) return 1;
		if (commas && *s == 'M') {
			const char *p = s + 1;
			/* Digits only, as getint reads them: "M 1" is month 0. */
			int m = 0;
			for (const char *q = p; *q >= '0' && *q <= '9' && m < 100; q++) m = m * 10 + *q - '0';
			if (m < 1 || m > 12) return 2;
			if (digits_of(&p), !*p++) return 3;
			if (digits_of(&p), !*p++) return 3;
		}
	}
	return 0;
}
void fuzz_one(void)
{
	long long when = 0;
	for (int i = 0; i < 8; i++) when = (unsigned long long)when << 8 | byte();
	char *s = text(rest(), left());
	int bad = judge(s);
	if (undefined("tz-path", !!strchr(s, '/') && (*s == ':' || *s == '/' || *s == '.'))) return;
	if (uncompared("tz-number", bad == 1) || uncompared("tz-month", bad == 2) || uncompared("tz-rule-end", bad == 3)) return;
	/* The zone of the input before this one must not be remembered. */
	setenv("TZ", "RESET0", 1), tzset(), setenv("TZ", s, 1), tzset();
	put_text("tzname[0]", tzname[0]), put_text("tzname[1]", tzname[1]), put_int("timezone", timezone), put_int("daylight", daylight);
	const time_t times[] = {when, (time_t)(when % 4102444800), 1711846800, 1729990800, 951782400};
	for (int i = 0; i < 5; i++) {
		struct tm t = {0};
		errno = 7777;
		int done = !!localtime_r(times + i, &t);
		put_int("localtime", done), put_int("errno", errno);
		show(&t);
		t.tm_isdst = i % 3 - 1, t.tm_min += (int)(when & 255);
		CALL("mktime", long long, mktime(&t));
		show(&t);
	}
}

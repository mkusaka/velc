/* Text to a struct tm: what the members have before the call, format, 0, text */
#define _GNU_SOURCE
#include <limits.h>
#include <stdlib.h>
#include <time.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"%a", "%A", "%b", "%B", "%h", "%c", "%C", "%d", "%e", "%D", "%F", "%H", "%I", "%j", "%m", "%M", "%n", "%t", "%p", "%r", "%R", "%s", "%S", "%T", "%U", "%W", "%V",
	"%g", "%G", "%u", "%w", "%x", "%X", "%y", "%Y", "%z", "%Z", "%%", "%+", "%12Y", "%010F", "%Ey", "%Od", "%18446744073709551616Y", "%4294967298Y", "Mon", "Monday", "wed", "May", "september", "Dec", "AM", "pm",
	"CET", "CEST", "+0130", "-1200", "2024-02-29", "23:59:60", "02/29/24", "12:00:00 AM", "Thu Jan  1 00:00:00 1970", "366", "2147483647", "2147483648", "-2147481748", "21474836", " ", "\t\n", 0};
const size_t fuzz_max = 200;
void fuzz_setup(void) { setenv("TZ", "CET-1CEST,M3.5.0,M10.5.0/3", 1), tzset(); }

/* Whether at most width digits behind a sign leave the range of int in musl, for %C also when it is made a year. */
static int overflows(const char *s, size_t width, char kind)
{
	int negative = *s == '-';
	long long v = 0;
	if (*s == '+' || *s == '-') s++;
	for (; width-- && *s >= '0' && *s <= '9'; s++) if (v < 1ll << 40) v = v * 10 + *s - '0';
	if (kind == 'C') return v > (negative ? 21474816 : 21474836);
	return v > (negative && kind == 'Y' ? INT_MAX - 1899ll : INT_MAX);
}
enum { FINE, ZONE, NUMBER };
/* What musl must not be asked. The format up to a conversion tells where in the text it begins. */
static int judge(const char *s, const char *format)
{
	char before[201], date[20];
	for (const char *f = format; *f; ) {
		const char *from = f;
		if (*f++ != '%') continue;
		if (*f == '+') f++;
		int width = -1;
		if (*f >= '0' && *f <= '9') width = strtoul(f, (char **)&f, 10);
		char kind = *f;
		if (!kind) break;
		f++;
		if (kind != 'Z' && kind != 'F' && !(kind == 'C' && width > 7) && !((kind == 'Y' || kind == 'G') && width > 9)) continue;
		memcpy(before, format, from - format), before[from - format] = 0;
		struct tm t = {0};
		const char *at = strptime(s, before, &t);
		if (!at) break;
		if (kind == 'Z') {
			if (strncmp(at, tzname[0], strlen(tzname[0])) && strncmp(at, tzname[1], strlen(tzname[1]))) return ZONE;
			continue;
		}
		size_t most = width;
		if (kind == 'F') {
			/* musl takes the date from a copy without leading zeros, with "%12Y-%m-%d". */
			size_t n = 0;
			if (*at == '+' || *at == '-') date[n++] = *at++;
			while (*at == '0' && at[1] >= '0' && at[1] <= '9') at++;
			for (; *at && n < most && n < 19; ) date[n++] = *at++;
			date[n] = 0, at = date, most = 12, kind = 'Y';
		}
		if (overflows(at, most, kind)) return NUMBER;
	}
	return FINE;
}
void fuzz_one(void)
{
	int old = (signed char)byte();
	size_t n = strnlen((const char *)rest(), left());
	char *format = text(rest(), n);
	part(n);
	if (left()) byte();
	char *s = text(rest(), left());
	int bad = judge(s, format);
	if (uncompared("strptime-zone", bad == ZONE) || uncompared("strptime-overflow", bad == NUMBER)) return;
	/* All bytes of the structure are compared, also those that no member has. */
	struct tm *t = room(sizeof *t);
	t->tm_sec = t->tm_min = t->tm_hour = t->tm_mday = t->tm_mon = t->tm_year = t->tm_wday = t->tm_yday = t->tm_isdst = old;
	t->tm_gmtoff = old, t->tm_zone = (void *)64;
	errno = 7777;
	char *end = strptime(s, format, t);
	int error = errno;
	put_at("end", end, s), put_int("errno", error), put("tm", t, sizeof *t);
}

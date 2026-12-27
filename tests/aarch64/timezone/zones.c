/* Print what each TZ value on standard input gives. One process handles all
 * of them, so results kept from the previous value would show. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static void show(const char *what, const struct tm *t)
{
	char text[200] = "";
	if (!t) {
		printf("  %s null %d\n", what, errno);
		return;
	}
	strftime(text, sizeof text, "%F %T %j %u %z %Z", t);
	printf("  %s %s dst %d off %ld zone %s\n", what, text, t->tm_isdst, t->tm_gmtoff, t->tm_zone);
}

/* Every member, also after an error. */
static void members(const char *what, const struct tm *r, const struct tm *t)
{
	printf("  %s %d errno %d: %d %d %d %d %d %d %d %d dst %d off %ld zone %s\n", what, !!r, errno, t->tm_sec, t->tm_min, t->tm_hour,
		t->tm_mday, t->tm_mon, t->tm_year, t->tm_wday, t->tm_yday, t->tm_isdst, t->tm_gmtoff, t->tm_zone);
	errno = 0;
}
/* Around the first and the last second that struct tm can hold, and around the
 * times that localtime_r refuses at once: only the latter leave the zone alone. */
static void edges(void)
{
	static const time_t ends[] = {-67768040609740800, 67768036191676799, -2147483648 * 31622400, 2147483647 * 31622400};
	static const int steps[] = {-90000, -7200, -1, 0, 1, 7200, 90000};
	for (int i = 0; i < 4; i++) for (int k = 0; k < 7; k++) {
		time_t t = ends[i] + steps[k];
		struct tm old = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, "old"}, tm = old, *p;
		printf("  edge %lld\n", (long long)t);
		errno = 0;
		p = localtime_r(&t, &tm), members("localtime_r", p, &tm);
		if (p) tm.tm_isdst = -1, printf("  mktime %lld ", (long long)mktime(&tm)), members("", 0, &tm);
		tm = old, p = gmtime_r(&t, &tm), members("gmtime_r", p, &tm);
		struct tm *own = localtime(&(time_t){0});
		*own = old, p = localtime(&t), members("localtime", p, own);
		own = gmtime(&(time_t){0});
		*own = old, p = gmtime(&t), members("gmtime", p, own);
	}
}

int main(int argc, char **argv)
{
	static const time_t times[] = {
		0, 1, -1, 1700000000, 1710000000, 1720000000, 1729990800, 1743296400, 1711846799, 1711846800, 1711846801,
		-2208988800, -5000000000, 2145916800, 2147483647, 2147483648, 4102444800, 32503680000, 253402300800,
		-62135596800, 951782400, 1709164800, 1709251199, 1735689599, 1735689600,
	};
	char line[8192];
	int quick = argc > 1;
	while (fgets(line, sizeof line, stdin)) {
		line[strcspn(line, "\n")] = 0;
		if (!strcmp(line, "(unset)")) unsetenv("TZ");
		else setenv("TZ", line, 1);
		printf("TZ=%.60s\n", line);
		errno = 0;
		tzset();
		printf("  tzset %d %s %s %ld %d\n", errno, tzname[0], tzname[1], timezone, daylight);
		for (size_t i = 0; i < sizeof times / sizeof *times; i += quick ? 5 : 1) {
			errno = 0;
			struct tm tm, *t = localtime_r(&times[i], &tm);
			show("local", t);
			if (!t) continue;
			for (int dst = -1; dst < 2; dst++) {
				struct tm back = tm;
				back.tm_isdst = dst;
				back.tm_hour += dst == 0;
				errno = 0;
				time_t r = mktime(&back);
				printf("  mktime %lld errno %d ", (long long)r, errno);
				show("", &back);
			}
			printf("  after %s %s %ld %d\n", tzname[0], tzname[1], timezone, daylight);
			/* asctime stops the program for years of five digits. */
			if (tm.tm_year > -2800 && tm.tm_year < 8000) printf("  %s", ctime(&times[i]));
		}
		edges();
		/* A skipped and a repeated hour under many rules. */
		for (int m = 0; m < 12; m += quick ? 3 : 1) for (int h = 0; h < 4; h++) {
			struct tm t = {.tm_year = 124, .tm_mon = m, .tm_mday = 31, .tm_hour = h, .tm_min = 30, .tm_isdst = -1};
			errno = 0;
			long long r = mktime(&t);
			printf("  wall %d %d %lld ", m, h, r);
			show("", &t);
		}
	}
	return 0;
}

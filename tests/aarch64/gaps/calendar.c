/* Broken-down times with members outside their ranges, and years at the ends
   of what struct tm can hold. */
#include "gaps.h"
#include <limits.h>
#include <time.h>

static void show(const char *what, const struct tm *t, long long r, int e)
{
	printf("%s = %lld errno %d: %d-%d-%d %d:%d:%d wday %d yday %d dst %d off %ld\n", what, r, e, t->tm_year, t->tm_mon,
		t->tm_mday, t->tm_hour, t->tm_min, t->tm_sec, t->tm_wday, t->tm_yday, t->tm_isdst, t->tm_gmtoff);
}

/* The counts of weeks for any day of the week and of the year. */
static void weeks(void)
{
	static const int days[] = {INT_MIN, -400, -8, -7, -6, -1, 0, 1, 2, 3, 6, 7, 100, 358, 359, 360, 361, 362, 363, 364, 365,
		366, 367, 371, 372, 400, 100000, INT_MAX - 7, INT_MAX - 1};
	static const int week[] = {INT_MIN, -8, -7, -6, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 13, 100, INT_MAX};
	static const int years[] = {0, 100, 119, 120, 121, 200, -1900, -1901, INT_MIN, INT_MAX};
	for (int y = 0; y < 10; y++)
		for (int d = 0; d < 29; d++)
			for (int w = 0; w < 17; w++) {
				struct tm t = {.tm_year = years[y], .tm_yday = days[d], .tm_wday = week[w]};
				char b[200] = "";
				size_t n = strftime(b, sizeof b, "%U %W %V %g %G %u %w %j %a %A", &t);
				if (!y || (d * 17 + w) % 7 == y % 7) printf("%d %d %d: %zu %s\n", years[y], days[d], week[w], n, b);
			}
}

int main(void)
{
	static const int edge[] = {-100000, -1, 0, 1, 11, 12, 1000000, INT_MAX};
	char b[200];
	weeks();
	for (int zone = 0; zone < 4; zone++) {
		setenv("TZ", (const char *[]){"UTC0", "A-5", "B7C,M3.2.0,M11.1.0", "D-1E,M3.5.0,M10.5.0/3"}[zone], 1);
		tzset();
		for (int i = 0; i < 8 * 8 * 2; i++) {
			struct tm t = {.tm_year = i & 1 ? INT_MAX : INT_MIN, .tm_mon = edge[i / 2 % 8], .tm_mday = edge[i / 16],
				.tm_hour = zone * 3, .tm_isdst = i % 3 - 1};
			struct tm u = t, v = t;
			b[0] = 0;
			size_t n = strftime(b, sizeof b, "%s", &t);
			printf("%d.%d %zu %s\n", zone, i, n, b);
			errno = 0;
			long long r = mktime(&u);
			show("mktime", &u, r, errno);
			errno = 0;
			r = timegm(&v);
			show("timegm", &v, r, errno);
		}
		/* The last and the first hours, with both answers for summer time. */
		for (int h = -48; h <= 48; h++)
			for (int dst = -1; dst < 2; dst++) {
				struct tm t = {.tm_year = h & 1 ? INT_MAX : INT_MIN, .tm_mon = h & 1 ? 11 : 0, .tm_mday = h & 1 ? 31 : 1,
					.tm_hour = (h & 1 ? 23 : 0) + h / 2, .tm_isdst = dst};
				errno = 0;
				long long r = mktime(&t);
				show("edge", &t, r, r == -1 ? errno : 0);
			}
	}
	struct tm t = {0};
	printf("%s", asctime(&t));
	for (int i = 0; i < 100; i++) {
		struct tm u = {.tm_mday = i, .tm_hour = 99 - i, .tm_min = i, .tm_sec = i, .tm_year = i * 99 - 1900, .tm_wday = i % 7,
			.tm_mon = i % 12};
		printf("%s", asctime_r(&u, b));
	}
	return 0;
}

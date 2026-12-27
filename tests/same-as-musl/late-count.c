/* Fields that are printed before they make the length too large. A record is the
   result, errno, the number of bytes that came to the stream and its ends. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

static unsigned long long total;
static char first[9], last[9];
static ssize_t take(void *unused, const char *p, size_t n)
{
	(void)unused;
	for (size_t i = 0; i < n && total + i < 8; i++) first[total + i] = p[i];
	if (n >= 8) memcpy(last, p + n - 8, 8);
	else memmove(last, last + n, 8 - n), memcpy(last + 8 - n, p, n);
	total += n;
	return n;
}
static void say(const char *name, int r, int e, FILE *f)
{
	fclose(f);
	printf("%s: %d %d, %llu bytes [%s] [%s]\n", name, r, e, total, first, last);
	total = 0;
	memset(first, 0, 9);
	memset(last, 0, 9);
}
#define F(print, ...) do { \
	FILE *f = fopencookie(0, "w", (cookie_io_functions_t){.write = take}); \
	static char room[1 << 16]; \
	setvbuf(f, room, _IOFBF, sizeof room); \
	errno = 0; \
	int r = print(f, __VA_ARGS__), e = errno; \
	say(#__VA_ARGS__, r, e, f); \
} while (0)
#define A(...) do { \
	char b[12]; \
	memset(b, '~', 12); \
	errno = 0; \
	int r = snprintf(b, 10, __VA_ARGS__), e = errno; \
	for (int i = 0; i < 12; i++) if (!b[i]) b[i] = '_'; \
	printf("%s: %d %d [%.12s]\n", #__VA_ARGS__, r, e, b); \
} while (0)

int main(void)
{
	/* Only the end of the first two is 2 GiB behind. */
	F(fprintf, "ab%2147483647f|", 1.5);
	F(fprintf, "ab%-2147483646ls|", L"xyz");
	F(fwprintf, L"ab%2147483646d|", 333);
	F(fwprintf, L"ab%2147483647c|", 'x');
	/* These are counted first. */
	F(fprintf, "ab%2147483646d|", 333);
	F(fprintf, "ab%2147483646c|", 'x');
	F(fprintf, "ab%2147483646lc|", (wint_t)0);
	F(fprintf, "ab%2147483646s|", "x");
	A("ab%2147483646ls|", L"xyz");
	A("ab%-2147483646ls|", L"xyz");
	A("ab%2147483646lc|", (wint_t)'x');
	A("ab%-2147483646C|", (wint_t)'x');
	A("ab%2147483646lc|", (wint_t)0);
	A("ab%1$2147483646ls|", L"xyz");
	A("ab%1$2147483646lc|", (wint_t)'x');
	A("ab%2147483646a|", 1.5);
	A("ab%1$.2147483640f|", 1.5);
	A("ab%1$.2147483640a|", 1.5);
	return 0;
}

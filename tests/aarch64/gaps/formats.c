/* Formats that are rejected, and what is written before; fields that are too
   large; positional arguments that are used twice. */
#include "gaps.h"
#include <wchar.h>

#define N(...)                                                                 \
	do {                                                                   \
		char b[200] = "untouched";                                     \
		errno = 0;                                                     \
		int r = snprintf(b, 150, __VA_ARGS__), e = errno;              \
		printf("%d errno %d [%s]", r, r < 0 ? e : 0, b);               \
		FILE *f = tmpfile();                                           \
		errno = 0, r = fprintf(f, __VA_ARGS__), e = errno;             \
		rewind(f), b[fread(b, 1, 150, f)] = 0;                         \
		printf(" file %d errno %d [%s]\n", r, r < 0 ? e : 0, b);       \
		fclose(f);                                                     \
	} while (0)
#define W(...)                                                                 \
	do {                                                                   \
		wchar_t b[200] = L"untouched";                                 \
		errno = 0;                                                     \
		int r = swprintf(b, 150, __VA_ARGS__), e = errno;              \
		printf("wide %d errno %d [%ls]", r, r < 0 ? e : 0, b);         \
		FILE *f = tmpfile();                                           \
		char c[200];                                                   \
		errno = 0, r = fwprintf(f, __VA_ARGS__), e = errno;            \
		fflush(f);                                                     \
		c[pread(fileno(f), c, 150, 0)] = 0;                            \
		printf(" file %d errno %d [%s]\n", r, r < 0 ? e : 0, c);       \
		fclose(f);                                                     \
	} while (0)
#define BOTH(f, ...)                                                           \
	do {                                                                   \
		N(f, __VA_ARGS__);                                             \
		W(L"" f, __VA_ARGS__);                                         \
	} while (0)

/* The whole array after a length above INT_MAX, without a file: musl would write
   two gigabytes to it. */
#define FULL(...)                                                              \
	do {                                                                   \
		char b[40];                                                    \
		memset(b, '~', sizeof b);                                      \
		errno = 0;                                                     \
		int r = snprintf(b, 32, __VA_ARGS__), e = errno;               \
		printf("full %d errno %d %zu [%.40s]\n", r, e, strnlen(b, 40), b); \
	} while (0)
int main(void)
{
	static const char *bad[] = {"abc%k", "a%m%k", "abc%", "ab%l", "a%-+ #0'", "a%5.3", "a%hhs", "a%lld%k", "a%d%k",
		"a%s%", "%%%k", "a%%b%k", "a%99999999999d", "a%d%99999999999d", "a%*k", "a%.*k", "a%.99999999999k", "a%Ld", "a%hf",
		"a%lm", "a%lp", "a%llc", "a%Lc", "a$%k", "a%k$", "%1$m", "a%1$k", "a%1$d%k", "a%1$d%2$k", "a%2$d", "a%1$*d", "a%1$.*d"};
	for (size_t i = 0; i < sizeof bad / sizeof *bad; i++) {
		wchar_t w[40];
		mbstowcs(w, bad[i], 40);
		printf("%s: ", bad[i]);
		N(bad[i], 0, 0, 0);
		/* musl leaves errno alone when the wide form lacks a position. */
		if (strcmp(bad[i], "a%2$d")) W(w, 0, 0, 0);
	}
	long long n = 77;
	BOTH("%'d|%'.3d|%-'8d|%'08d", 12345, 12345, 7, 9);
	BOTH("%1$'d|", 12345);
	BOTH("%.99999999999s|", "xyz");
	BOTH("%.99999999999c|", 'x');
	BOTH("%.99999999999m|", 0);
	BOTH("ab%.99999999999d|", 3);
	BOTH("ab%.99999999999x|", 3);
	BOTH("ab%.99999999999p|", (void *)16);
	BOTH("ab%#.99999999999x|", 3);
	/* The flag # raises the precision to the digits and one more, whatever it was. */
	BOTH("ab%#.99999999999o|", 8);
	BOTH("ab%#.99999999999o|", 0);
	BOTH("ab%#09.2170000000lo|", 8l);
	BOTH("ab%1$#-9.99999999999o|", 8);
	BOTH("ab%.99999999999f|", 3.0);
	BOTH("ab%.99999999999n|", &n);
	printf("stored %lld\n", n);
	W(L"%.99999999999ls|", L"xyz");
	W(L"%.99999999999lc|", L'x');
	N("%.99999999999ls|", L"xyz");
	BOTH("%1$.99999999999s|", "xx");
	BOTH("%1$.99999999999c|", 'x');
	BOTH("a%1$.99999999999d|", 3);
	N("a%1$.99999999999p|", (void *)16);
	n = 77;
	BOTH("ab%Ln|", &n);
	BOTH("ab%1$Ln|", &n);
	printf("stored %lld\n", n);
	N("ab%2147483645d|", 3);
	N("ab%2147483646d", 333);
	N("ab%-2147483646d", 333);
	N("ab%2147483646s", "x");
	N("ab%-2147483646c", 'x');
	N("ab%.2147483647d", -3);
	N("ab%1$2147483646d", 333);
	N("ab%1$.2147483647d", -3);
	/* A floating conversion is printed before it is counted. */
	FULL("0000000000000%2147483647Lg", 0.0L);
	FULL("ab%2147483647f", 1.5);
	FULL("ab%-2147483647f", 1.5);
	FULL("ab%02147483647f", -1.5);
	FULL("ab%2147483646Lg", 1.5L);
	FULL("ab%2147483647a", 1.5);
	FULL("ab%.2147483640f", 1.5);
	FULL("ab%2147483647e", 1.0 / 0);
	FULL("ab%1$2147483647f", 1.5);
	FULL("ab%2147483647d", 3);
	BOTH("%1$d %1$x %1$o %1$u %1$c|", 65);
	BOTH("%1$hhd %1$hd %1$d|", 65);
	BOTH("%1$*1$d|%1$.*1$x", 4);
	BOTH("%2$*1$d %1$x|", 4, 5);
	BOTH("%1$ld %1$lx %1$zu %1$jd %1$td %1$lld|", 5L);
	N("%1$s %1$p|", (char *)0);
	N("%1$n%1$hhn%1$lln|", &n);
	W(L"%1$ls %1$S|", L"hi");
	W(L"%1$n%1$hhn%1$lln|", &n);
	N("%m%1$d|", 3);
	N("%1$d%m|", 3);
	return 0;
}

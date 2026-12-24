/* Text that a locale file or an application catalogue replaces. */
#define _GNU_SOURCE
#include <errno.h>
#include <getopt.h>
#include <langinfo.h>
#include <libintl.h>
#include <locale.h>
#include <netdb.h>
#include <regex.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

static void options(const char *what, int count, const char *a, const char *b)
{
	char *v[] = { "prog", (char *)a, (char *)b, 0 };
	static const struct option longs[] = { { "alpha", 1, 0, 'a' }, { "alpine", 0, 0, 'b' }, { "none", 0, 0, 'n' }, { 0 } };
	optind = 0;
	int r = getopt_long(count, v, "xy:\xc3\xa9", longs, 0);
	printf("%s: %d opt %d index %d\n", what, r, optopt, optind);
}
static void all(const char *title, const char *dir)
{
	printf("== %s: %s\n", title, setlocale(LC_ALL, 0));
	static const int errors[] = { 0, ENOENT, EINVAL, EILSEQ, 4095, -1 };
	locale_t cur = duplocale(uselocale(0)), c = newlocale(LC_ALL_MASK, "C", 0);
	for (size_t i = 0; i < sizeof errors / sizeof *errors; i++) {
		char b[8] = "";
		int r = strerror_r(errors[i], b, sizeof b);
		printf("E %s|%s|%s|%d %s\n", strerror(errors[i]), strerror_l(errors[i], cur), strerror_l(errors[i], c), r, b);
	}
	errno = ENOENT; printf("%m\n");
	errno = ENOENT; perror("perror");
	printf("S %s|%s\n", strsignal(11), strsignal(1000));
	printf("G %s|%s H %s\n", gai_strerror(EAI_NONAME), gai_strerror(12345), hstrerror(1));
	char b[64];
	printf("R %zu", regerror(REG_NOMATCH, 0, b, sizeof b)); printf(" %s\n", b);
	options("bad", 2, "-q", 0); options("argument", 2, "-y", 0); options("long", 2, "--nope", 0);
	options("extra", 2, "--none=1", 0); options("needs", 2, "--alpha", 0); options("ambiguous", 2, "--al", 0);
	options("high", 2, "-\xc3\xa9", 0); options("high bad", 2, "-\xc3\xa8", 0); options("invalid", 2, "-\xff", 0);

	for (int i = 0; i < 6; i++) for (int k = 0; k < 0x33; k++) {
		const char *a = nl_langinfo(i << 16 | k), *l = nl_langinfo_l(i << 16 | k, cur), *n = nl_langinfo_l(i << 16 | k, c);
		if (*a || *l || *n) printf("L %d %d %s|%s|%s\n", i, k, a, l, n);
	}
	struct tm tm = { .tm_sec = 5, .tm_min = 4, .tm_hour = 15, .tm_mday = 6, .tm_mon = 4, .tm_year = 99, .tm_wday = 4, .tm_yday = 125 };
	static const char *f[] = { "%a", "%A", "%b", "%B", "%h", "%p", "%c", "%x", "%X", "%r", "%D", "%T", "%F", "[%Ec|%Ex|%OH]", "%c%c", "%9Y%x" };
	for (size_t i = 0; i < sizeof f / sizeof *f; i++) for (int size = 100; size > 3; size = size == 100 ? 12 : size / 2) {
		char out[100] = "~"; wchar_t w[100] = L"~", wf[32];
		size_t n = strftime(out, size, f[i], &tm);
		printf("T %s/%d %zu %s", f[i], size, n, n ? out : "");
		n = strftime_l(out, size, f[i], &tm, c); printf("|%zu %s", n, n ? out : "");
		n = strftime_l(out, size, f[i], &tm, cur); printf("|%zu %s", n, n ? out : "");
		swprintf(wf, 32, L"%s", f[i]);
		n = wcsftime(w, size, wf, &tm); printf("|%zu", n);
		for (size_t k = 0; k < n; k++) printf(" %x", (unsigned)w[k]);
		printf("\n");
	}
	static const char *in[] = { "Mai", "May", "Donnerstag 7", "Thursday 7", "nachm", "PM" };
	static const char *pf[] = { "%b", "%b", "%A %d", "%A %d", "%p", "%p" };
	for (int i = 0; i < 6; i++) {
		struct tm z = { .tm_hour = 3 };
		char *e = strptime(in[i], pf[i], &z);
		printf("P %s %d %d %d %d\n", in[i], e ? (int)(e - in[i]) : -1, z.tm_mon, z.tm_wday, z.tm_hour);
	}
	printf("B %s\n", bindtextdomain("app", dir) ? "bound" : "failed");
	textdomain("app");
	for (int i = -1; i < 7; i++) {
		errno = 77;
		printf("M %d %s|%s", i, dcgettext(0, "hello", i), dcgettext("absent", "hello", i));
		for (int n = 0; n < 6; n++) printf("|%s", dcngettext("app", "one", "many", n, i));
		printf("|%d\n", errno);
	}
	printf("M %s %s %s\n", gettext("hello"), ngettext("one", "many", 3), dgettext("app", "missing"));
	fflush(stdout);
	freelocale(cur);
}
int main(int argc, char **argv)
{
	setvbuf(stdout, 0, _IOLBF, 0);
	const char *dir = argv[1];
	all("initial", dir);
	static const char *names[] = { "", "de_DE", "de_DE.UTF-8", "de_AT.UTF-8@euro", "de_CH@euro", "de", "sr@latin", "xx_YY", "C.UTF-8", "two", "broken", "empty", "swapped", "C" };
	for (size_t i = 0; i < sizeof names / sizeof *names; i++) { setlocale(LC_ALL, names[i]); all(names[i], dir); }
	setlocale(LC_ALL, "C"); setlocale(LC_MESSAGES, "de_DE"); all("messages only", dir);
	setlocale(LC_ALL, "C"); setlocale(LC_TIME, "de_DE"); all("time only", dir);
	uselocale(newlocale(LC_ALL_MASK, "de_DE", 0)); all("thread", dir);
	return 0;
}

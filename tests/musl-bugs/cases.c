/* Errors of musl that docs/porting/musl-differences.tsv lists as bugs. Each case
 * runs in its own process and returns 1 if the answer is right. A signal or no end within
 * ten seconds is wrong too. */
#define _GNU_SOURCE
#include <aio.h>
#include <errno.h>
#include <fcntl.h>
#include <fenv.h>
#include <float.h>
#include <fnmatch.h>
#include <limits.h>
#include <locale.h>
#include <malloc.h>
#include <math.h>
#include <nl_types.h>
#include <pthread.h>
#include <regex.h>
#include <resolv.h>
#include <semaphore.h>
#include <grp.h>
#include <shadow.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
#include <iconv.h>

/* The last `n` bytes in front of a page without access. */
static unsigned char *edge(size_t n)
{
	size_t room = (n + 65535 & -65536UL);
	unsigned char *p = mmap(0, room + 65536, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	mprotect(p + room, 65536, PROT_NONE);
	return p + room - n;
}

static void put(const char *path, const void *s, size_t n)
{
	int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY, 0600);
	if (write(fd, s, n) != (ssize_t)n) _exit(9);
	close(fd);
}

static int moved;
static ssize_t six(void *c, char *b, size_t n) { memcpy(b, "abcdef", 6); return 6; }
static int move(void *c, off_t *to, int whence) { moved = *to > 0; return 0; }
static int M02(void)
{
	/* Five bytes are unread: the sum wraps to a large positive distance. */
	FILE *f = fopencookie(0, "r", (cookie_io_functions_t){.read = six, .seek = move});
	getc(f);
	fseeko(f, LLONG_MIN, SEEK_CUR);
	return !moved;
}

static ssize_t greedy(void *c, char *b, size_t n) { memset(b, 'x', n); return n + 100000; }
static int M05(void)
{
	FILE *f = fopencookie(0, "r", (cookie_io_functions_t){.read = greedy});
	for (int i = 0; i < 5000; i++) {
		int c = getc(f);
		if (c == EOF) return 1;
		if (c != 'x') return 0;
	}
	return 0;
}

static int M06(void)
{
	unsigned char b[2] = {'k', 'k'};
	FILE *f = fmemopen(b, 0, "w+");
	return b[0] == 'k' && (!f || !fclose(f));
}

static long long written;
static ssize_t sum(void *c, const char *b, size_t n) { written += n; return n; }
static int M19(void)
{
	FILE *f = fopencookie(0, "w", (cookie_io_functions_t){.write = sum});
	int r = fprintf(f, "%.2147483640e", 1.5);
	return fflush(f) || r < 0 || r == written;
}

static int M22(void)
{
	FILE *f = fopen("/dev/full", "w");
	setvbuf(f, 0, _IONBF, 0);
	errno = 0;
	return fwprintf(f, L"%dabc", 1) < 0 && errno == ENOSPC;
}

static int M23(void)
{
	char b[8] = "";
	return sscanf("abc", "%4294967297s", b) == 1 && !strcmp(b, "abc");
}

static int M25(void)
{
	char *s = 0;
	return swscanf(L"\x3042", L"%mc", &s) == 1 && !memcmp(s, "\xe3\x81\x82", 3) && malloc_usable_size(s) >= 3;
}

static int M26(void)
{
	int n = 0;
	put("digits", "1a", 2);
	FILE *f = fopen("digits", "r");
	setvbuf(f, 0, _IONBF, 0);
	return fwscanf(f, L"%d", &n) == 1 && n == 1 && fgetwc(f) == 'a';
}

static int M31(void)
{
	mbstate_t st = {0};
	wchar_t w[4];
	const char s[] = "xA", *p = s + 1;
	mbrtowc(0, "\xe3", 1, &st);
	return mbsrtowcs(w, &p, 4, &st) == (size_t)-1 && p >= s + 1;
}

static int M32(void)
{
	mbstate_t st = {0};
	wchar_t w[64] = {0};
	const char *p = "\x81\x82" "abcdefghijklmnop";
	mbrtowc(0, "\xe3", 1, &st);
	mbsrtowcs(w, &p, 0, &st);
	for (int i = 0; i < 64; i++) if (w[i]) return 0;
	return 1;
}

static int turn(const char *from, const char *s, size_t n, uint32_t *out)
{
	iconv_t cd = iconv_open("UTF-32LE", from);
	char *in = (char *)s, *o = (char *)out;
	size_t room = 16;
	return iconv(cd, &in, &n, &o, &room) == (size_t)-1 ? -errno : (int)(16 - room) / 4;
}
static int M33(void)
{
	uint32_t w[4] = {0};
	return turn("GB18030", "\x90\x30\x81\x30", 4, w) == 1 && w[0] == 0x10000;
}
static int M34(void)
{
	uint32_t w[4] = {0};
	return turn("ISO-2022-JP", "\x1b(\xc2\x30\x21", 5, w) == -EILSEQ;
}

const char *dcngettext(const char *, const char *, const char *, unsigned long, int);
char *bindtextdomain(const char *, const char *), *textdomain(const char *);
/* A message file: `n` messages of which the first is "m" with one form. */
static int translate(uint32_t n, size_t size)
{
	uint32_t w[32] = {0x950412de, 0, n, 28, 28 + 8 * 2, 0, 0};
	char *t = (char *)w;
	w[7] = 1; w[8] = 64; w[9] = 1; w[10] = 66;
	w[11] = 3; w[12] = 68; w[13] = 5; w[14] = 72;
	memcpy(t + 64, "m\0o\0one\0other", 14);
	mkdir("xx", 0700); mkdir("xx/LC_MESSAGES", 0700);
	put("xx/LC_MESSAGES/d.mo", w, size);
	setenv("MUSL_LOCPATH", ".", 1);
	setlocale(LC_ALL, "xx");
	bindtextdomain("d", getcwd(0, 0));
	textdomain("d");
	return 0;
}
static int M27(void)
{
	/* The next float above is the first one, and musl gives the second. */
	float up, down;
	fesetround(FE_UPWARD);
	up = strtof("0x1ffffff0f", 0);
	fesetround(FE_DOWNWARD);
	down = strtof("-0x1ffffff0f", 0);
	fesetround(FE_TONEAREST);
	float want = LDBL_MANT_DIG == 64 ? 0x1.000002p33f : 0x1p33f;
	return up == want && down == -want;
}

static int M27_users(void)
{
	float wide, item;
	fesetround(FE_UPWARD);
	wide = wcstof(L"0x1ffffff0f", 0);
	int n = sscanf("0x1ffffff0f", "%f", &item);
	fesetround(FE_TONEAREST);
	float want = LDBL_MANT_DIG == 64 ? 0x1.000002p33f : 0x1p33f;
	return wide == want && n == 1 && item == want;
}

static int M27_double(void)
{
	/* 31 bits are left: 0x40000000.c and 0x40000001.4 of the last one, to nearest. */
	int low = LDBL_MANT_DIG == 64 ? 0x40000000 : 0x40000001;
	int high = LDBL_MANT_DIG == 64 ? 0x40000002 : 0x40000001;
	return strtod("0x80000001.8p-1075", 0) == low * 0x1p-1074 && strtod("0x80000002.8p-1075", 0) == high * 0x1p-1074;
}

static int M27_long(void)
{
	char s[40];
	int low = LDBL_MIN_EXP - LDBL_MANT_DIG;
	long double want = scalbnl(0x40000001, low);
	snprintf(s, sizeof s, "0x80000001.8p%d", low - 1);
	/* Default x86-64 binary80 uses musl's two x87 rounding operations. */
	if (strtold(s, 0) != (LDBL_MANT_DIG == 64 ? scalbnl(0x40000000, low) : want)) return 0;
	snprintf(s, sizeof s, "0x80000002.8p%d", low - 1);
	return strtold(s, 0) == (LDBL_MANT_DIG == 64 ? scalbnl(0x40000002, low) : want);
}

#if LDBL_MANT_DIG == 113
static int M27_quad(void)
{
	/* Behind the last bit there is less than its half, and once more than that. */
	return strtold("0x1.000000000000000000000000000100001p0", 0) == 1 + 0x1p-112L && strtold("0x1.0000000000000000000000000002c", 0) == 1 + 0x3p-112L;
}
#endif

static int range(int right)
{
	int error = errno;
	errno = 0;
	return right && error == ERANGE;
}
static int stays(int right)
{
	return right && !errno;
}
static int hex_range(int right)
{
	return LDBL_MANT_DIG == 64 ? stays(right) : range(right);
}
static int M105(void)
{
	errno = 0;
	return hex_range(strtof("0x1p128", 0) == HUGE_VALF) && hex_range(strtof("-0x1.ffffffp127", 0) == -HUGE_VALF) && hex_range(strtof("0x1p177", 0) == HUGE_VALF);
}
static int M105_double(void)
{
	errno = 0;
	return hex_range(strtod("0x1p1024", 0) == HUGE_VAL) && hex_range(strtod("0x1p1102", 0) == HUGE_VAL);
}
static int M105_long(void)
{
	errno = 0;
	if (LDBL_MANT_DIG == 64)
		return stays(strtold("0x1p16384", 0) == HUGE_VALL) && stays(strtold("-0x1p16473", 0) == -HUGE_VALL);
	return range(strtold("0x1p16384", 0) == HUGE_VALL) && range(strtold("-0x1p16473", 0) == -HUGE_VALL);
}
static int M105_wide(void)
{
	errno = 0;
	if (!hex_range(wcstof(L"0x1p128", 0) == HUGE_VALF) || !hex_range(wcstod(L"0x1p1024", 0) == HUGE_VAL)) return 0;
	int infinite = wcstold(L"0x1p16384", 0) == HUGE_VALL;
	return LDBL_MANT_DIG == 64 ? stays(infinite) : range(infinite);
}
/* An exact result or one rounded up to the smallest normal value leaves errno alone. */
static int M106(void)
{
	errno = 0;
	return stays(strtof("0x1p-149", 0) == 0x1p-149f) && stays(strtof("-0x0.fffffep-126", 0) == -0x0.fffffep-126f) && stays(strtof("0x0.ffffffp-126", 0) == FLT_MIN)
		&& hex_range(strtof("0x1.8p-151", 0) == 0) && hex_range(strtof("0x1.8p-150", 0) == 0x1p-149f) && hex_range(strtof("-0x0.fffffe4p-126", 0) == -0x0.fffffep-126f);
}
static int M106_double(void)
{
	errno = 0;
	return stays(strtod("0x1p-1074", 0) == 0x1p-1074) && stays(strtod("0x0.fffffffffffff8p-1022", 0) == DBL_MIN)
		&& hex_range(strtod("0x1.8p-1076", 0) == 0) && hex_range(strtod("0x0.fffffffffffff4p-1022", 0) == 0x0.fffffffffffffp-1022);
}
static int M106_flags(void)
{
	fesetround(FE_UPWARD);
	feclearexcept(FE_ALL_EXCEPT);
	double x = strtod("0x1.fffffffffffffp-1076", 0);
	int flags = fetestexcept(FE_ALL_EXCEPT);
	fesetround(FE_TONEAREST);
	return x == 0x1p-1074 && flags == (LDBL_MANT_DIG == 64 ? FE_INEXACT : FE_UNDERFLOW | FE_INEXACT);
}
static int M106_scan_flags(void)
{
	double x = -1;
	fesetround(FE_UPWARD);
	feclearexcept(FE_ALL_EXCEPT);
	int n = sscanf("0x1.fffffffffffffp-1076", "%lf", &x);
	int flags = fetestexcept(FE_ALL_EXCEPT);
	fesetround(FE_TONEAREST);
	return n == 1 && x == 0x1p-1074 && flags == (LDBL_MANT_DIG == 64 ? FE_INEXACT : FE_UNDERFLOW | FE_INEXACT);
}
static int M106_long(void)
{
	char s[40];
	int low = LDBL_MIN_EXP - LDBL_MANT_DIG;
	long double least = scalbnl(1, low);
	errno = 0;
	snprintf(s, sizeof s, "0x1p%d", low);
	if (!stays(strtold(s, 0) == least)) return 0;
	snprintf(s, sizeof s, "0x1.8p%d", low - 2);
	int zero = strtold(s, 0) == 0;
	if (!(LDBL_MANT_DIG == 64 ? stays(zero) : range(zero))) return 0;
	snprintf(s, sizeof s, "0x3.4p%d", low);
	int subnormal = strtold(s, 0) == 3 * least;
	return LDBL_MANT_DIG == 64 ? stays(subnormal) : range(subnormal);
}
static int M106_wide(void)
{
	errno = 0;
	if (!stays(wcstod(L"0x1p-1074", 0) == 0x1p-1074) || !hex_range(wcstof(L"0x1.8p-151", 0) == 0) || !hex_range(wcstod(L"0x1.8p-1076", 0) == 0)) return 0;
	int zero = wcstold(L"0x1.8p-16500", 0) == 0;
	return LDBL_MANT_DIG == 64 ? stays(zero) : range(zero);
}
/* The same for decimal numbers, where the result is a power of two. */
static int M107(void)
{
	char s[200];
	errno = 0;
	snprintf(s, sizeof s, "%.149f", 0x1p-149);
	return stays(strtof(s, 0) == 0x1p-149f) && stays(strtof("1.17549432e-38", 0) == FLT_MIN)
		&& range(strtof("1.1e-45", 0) == 0x1p-149f) && range(strtof("-2.5e-45", 0) == -0x1p-148f) && range(strtof("5.8774714e-39", 0) == 0x1p-127f);
}
static int M107_others(void)
{
	/* 0.75 of the smallest number, in digits enough for each. */
	long double least = scalbnl(1, LDBL_MIN_EXP - LDBL_MANT_DIG);
	errno = 0;
	if (!range(strtod("3.7e-324", 0) == 0x1p-1074) || !range(wcstof(L"1.1e-45", 0) == 0x1p-149f) || !range(wcstod(L"3.7e-324", 0) == 0x1p-1074)) return 0;
	if (LDBL_MANT_DIG == 64)
		return stays(strtold("2.8e-4951", 0) == least) && stays(wcstold(L"2.8e-4951", 0) == least);
	return range(strtold("5e-4966", 0) == least) && range(wcstold(L"5e-4966", 0) == least);
}
static int M36(void)
{
	translate(0, 128);
	return !strcmp(dcngettext("d", "zz", 0, 1, LC_MESSAGES), "zz");
}
static int M38(void)
{
	/* One set whose messages lie 1 GiB behind the file. */
	uint32_t w[] = {0xff88ff89, 1, 12, 0x40000000, 0x40000000, 1, 1, 0};
	for (int i = 0; i < 8; i++) w[i] = __builtin_bswap32(w[i]);
	put("./cat", w, 32);
	nl_catd c = catopen("./cat", 0);
	return c == (nl_catd)-1 || !strcmp(catgets(c, 1, 1, "none"), "none");
}

static int M41(void)
{
	regex_t r;
	regmatch_t m;
	const char *s = "aa\xc3\xa9" "a";
	if (regcomp(&r, "\\(a\\)\\1*\xc3\xa9" "a", 0) || regexec(&r, s, 1, &m, 0)) return 0;
	return m.rm_eo <= (regoff_t)strlen(s);
}

static int M41_outside(void)
{
	/* The zero behind the subject equals the terminator that the wrong offset takes for the group. */
	regex_t r;
	regmatch_t m;
	char *s = (char *)edge(6);
	memcpy(s, "a<\xc3\xa9" "a", 6);
	return !regcomp(&r, "\\(a\\{1,\\}\\)\\1\\+", 0) && regexec(&r, s, 1, &m, 0) == REG_NOMATCH;
}

static int wide_reference(int i)
{
	/* The character ahead of a reference, or the first one of a search, has more than one byte. */
	static const struct { const char *pattern, *text; int all[2], group[2]; } cases[] = {
		{"\\(\xc3\xa9\\)a\\1", "\xc3\xa9" "a\xc3\xa9", {0, 5}, {0, 2}},
		{"\\(\xc3\xa9\\)\\1", "a\xc3\xa9\xc3\xa9", {1, 5}, {1, 3}},
		{"\\(a\\)\\1", "\xc3\xa9" "aa", {2, 4}, {2, 3}},
		{"\\(a*\\)b\\1", "\xc3\xa9" "aabaa", {2, 7}, {2, 4}},
		{"\\(a\\)\\1*\xc3\xa9" "a", "aa\xc3\xa9" "a", {0, 5}, {0, 1}},
		{"\\(\xe6\x9d\xb1.\\)\\1$", "\xc3\xa9\xe6\x9d\xb1\xc3\xa9\xe6\x9d\xb1\xc3\xa9", {2, 12}, {2, 7}},
	};
	regex_t r;
	regmatch_t m[2];
	return !regcomp(&r, cases[i].pattern, 0) && !regexec(&r, cases[i].text, 2, m, 0) && m[0].rm_so == cases[i].all[0] &&
		m[0].rm_eo == cases[i].all[1] && m[1].rm_so == cases[i].group[0] && m[1].rm_eo == cases[i].group[1];
}
#define WIDE(i) static int M98_##i(void) { return wide_reference(i); }
WIDE(0) WIDE(1) WIDE(2) WIDE(3) WIDE(4) WIDE(5)
static int later_start(const char *pattern, const char *text, int from, int to)
{
	/* The first start fails at the end of the subject, and a later one matches. */
	regex_t r;
	regmatch_t m[2];
	return !regcomp(&r, pattern, 0) && !regexec(&r, text, 2, m, 0) && m[0].rm_so == from && m[0].rm_eo == to;
}
static int M100_repeat(void) { return later_start("\\(.\\+\\)\\1", "abb", 1, 3); }
static int M100_end(void) { return later_start("\\(a*\\)\\1$", "b", 1, 1); }
static int M99(void)
{
	/* A reference in the group that it names: the same empty match again and again. */
	static const struct { const char *pattern, *text; int all, group; } cases[] = {
		{"\\(a\\1\\+\\)\\1\\+", "aa", 2, 1}, {"\\(\\(a\\)\\1\\+\\)\\1\\+", "aa", 2, 1}, {"\\(\\(\\2\\)a\\)*", "a", 1, 1},
	};
	for (int i = 0; i < 3; i++) {
		regex_t r;
		regmatch_t m[2];
		if (regcomp(&r, cases[i].pattern, 0) || regexec(&r, cases[i].text, 2, m, 0)) return 0;
		if (m[0].rm_so || m[0].rm_eo != cases[i].all || m[1].rm_so || m[1].rm_eo != cases[i].group) return 0;
		regfree(&r);
	}
	return 1;
}
static int M99_valid(void)
{
	/* Nothing in this one is outside of POSIX: both groups are complete ahead of their references. */
	regex_t r;
	regmatch_t m[3];
	if (regcomp(&r, "\\(b*\\)\\(a\\)\\1*\\2\\{1,\\}", 0) || regexec(&r, "aa", 3, m, 0)) return 0;
	regfree(&r);
	return !m[0].rm_so && m[0].rm_eo == 2 && !m[1].rm_so && !m[1].rm_eo && !m[2].rm_so && m[2].rm_eo == 1;
}
static int M43(void)
{
	return fnmatch("a\xff", "ab", FNM_PATHNAME) == FNM_NOMATCH;
}

static int zone(void)
{
	time_t t = 1700000000;
	struct tm *tm = localtime(&t);
	return tm && tm->tm_year == 123;
}
static int M47(void)
{
	/* A zone file that promises 0x10000000 changes and has none. */
	unsigned char b[88 + 44] = "TZif2";
	memcpy(b + 44, "TZif2", 5);
	b[44 + 32] = 0x10;
	b[44 + 39] = 1; b[44 + 43] = 4;
	put("bad", b, sizeof b);
	char tz[PATH_MAX + 8];
	snprintf(tz, sizeof tz, ":%s/bad", getcwd(0, 0));
	setenv("TZ", tz, 1);
	return zone();
}
static int M47_line(void)
{
	/* The last line of a file that fills its page begins a name with < and does not end it.
	 * musl goes on in the memory behind the file, and the name shows it. */
	size_t page = sysconf(_SC_PAGESIZE), chars = page - 44 - 7 - 44 - 6 - 3;
	unsigned char *b = calloc(1, page), *second = b + 44 + 7;
	memcpy(b, "TZif2", 5), b[39] = b[43] = 1;
	memcpy(second, "TZif2", 5), second[39] = 1, second[42] = chars >> 8, second[43] = chars, second[41] = chars >> 16;
	memcpy(b + page - 3, "\n<\n", 3);
	put("open", b, page);
	char tz[PATH_MAX + 8];
	snprintf(tz, sizeof tz, ":%s/open", getcwd(0, 0));
	setenv("TZ", tz, 1);
	return zone() && !*tzname[0];
}
static int M49(void)
{
	setenv("TZ", "AAA0BBB,M2000000000.1.0,M10.1.0", 1);
	return zone();
}
static int M51(void)
{
	char *s = (char *)edge(3);
	struct tm tm = {0};
	setenv("TZ", "AAA0BBB", 1);
	tzset();
	memcpy(s, "XY", 3);
	char *e = strptime(s, "%Z", &tm);
	return !e || e == s + 2;
}

static void *ask_date(void *unused)
{
	pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, 0);
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	getdate("2020");
	return 0;
}
static int M52(void)
{
	/* The thread waits for the contents of the pipe when it is cancelled. */
	pthread_t t;
	void *r;
	mkfifo("mask", 0600);
	setenv("DATEMSK", "mask", 1);
	int fd = open("mask", O_RDWR);
	pthread_create(&t, 0, ask_date, 0);
	usleep(300000);
	pthread_cancel(t);
	usleep(100000);
	if (write(fd, "%Y\n", 3) != 3) return 0;
	close(fd);
	pthread_join(t, &r);
	return r == 0;
}

static void tick(union sigval v) {}
static int M54(void)
{
	struct sigevent e = {.sigev_notify = SIGEV_THREAD};
	e.sigev_notify_function = tick;
	timer_t t;
	for (int i = 0; i < 2000; i++)
		if (timer_create(12345, &e, &t) != -1) return 0;
	return 1;
}

static sem_t M101_done;
static void *M101_ask(void *t) { pthread_cancel(*(pthread_t *)t); return 0; }
static void M101_wait(union sigval v)
{
	pthread_t self = pthread_self(), t;
	pthread_cleanup_push((void (*)(void *))sem_post, &M101_done);
	pthread_create(&t, 0, M101_ask, &self);
	pthread_detach(t);
	for (;;) pause();
	pthread_cleanup_pop(0);
}
static int M101(void)
{
	/* The request of another thread ends the second call too. */
	struct sigevent e = {.sigev_notify = SIGEV_THREAD};
	e.sigev_notify_function = M101_wait;
	timer_t t;
	if (timer_create(CLOCK_MONOTONIC, &e, &t)) return 0;
	timer_settime(t, 0, &(struct itimerspec){{0, 1000000}, {0, 1000000}}, 0);
	for (int i = 0; i < 3; i++) sem_wait(&M101_done);
	return 1;
}

static int M55(void)
{
	/* The number of microseconds wraps to 0. */
	return adjtime(&(struct timeval){LONG_MIN / 2, 0}, 0) == -1 && errno == EINVAL;
}

static int M56(void)
{
	int p[2];
	char c;
	if (pipe(p)) return 0;
	struct aiocb a = {.aio_fildes = p[0], .aio_buf = &c, .aio_nbytes = 1};
	const struct aiocb *l[] = {&a};
	aio_read(&a);
	return aio_suspend(l, 1, &(struct timespec){0, 2000000000}) == -1;
}

static int M57(void)
{
	pthread_attr_t big;
	pthread_attr_init(&big);
	pthread_attr_setstacksize(&big, SIZE_MAX / 8);
	struct sigevent e = {.sigev_notify = SIGEV_THREAD};
	e.sigev_notify_function = tick;
	e.sigev_notify_attributes = &big;
	struct aiocb *l[1] = {0};
	sigset_t now;
	int r = lio_listio(LIO_NOWAIT, l, 1, &e);
	pthread_sigmask(SIG_BLOCK, 0, &now);
	return r == -1 && !sigismember(&now, SIGUSR1);
}

static int M64(void)
{
	/* 2^30 + 2^19 wide characters of two columns, from one piece of memory. */
	size_t piece = 1 << 21, count = 2049;
	int fd = memfd_create("w", 0);
	if (ftruncate(fd, piece)) return 0;
	wchar_t *w = mmap(0, piece, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	wmemset(w, 0x4e00, piece / sizeof *w);
	char *all = mmap(0, piece * count, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
	for (size_t i = 0; i < count; i++)
		if (mmap(all + i * piece, piece, PROT_READ, MAP_SHARED | MAP_FIXED, fd, 0) == MAP_FAILED) return 0;
	return wcswidth((wchar_t *)all, piece / sizeof *w * count) == -1;
}

static int M65(void)
{
	/* The bytes behind the length of the last header are not zero. */
	union { struct cmsghdr h; char b[CMSG_SPACE(sizeof(int)) + CMSG_LEN(0)]; } u;
	int p[2];
	socketpair(AF_UNIX, SOCK_DGRAM, 0, p);
	memset(&u, 0x5a, sizeof u);
	struct msghdr m = {.msg_iov = &(struct iovec){"x", 1}, .msg_iovlen = 1, .msg_control = &u, .msg_controllen = sizeof u};
	struct cmsghdr *c = CMSG_FIRSTHDR(&m);
	c->cmsg_len = CMSG_LEN(sizeof(int)); c->cmsg_level = SOL_SOCKET; c->cmsg_type = SCM_RIGHTS;
	memcpy(CMSG_DATA(c), p, sizeof(int));
	c = (void *)(u.b + CMSG_SPACE(sizeof(int)));
	c->cmsg_len = CMSG_LEN(0); c->cmsg_level = SOL_SOCKET; c->cmsg_type = SCM_RIGHTS;
	return sendmsg(p[0], &m, 0) == 1;
}

static int M67(void)
{
	/* The known name refers to itself. */
	unsigned char b[64] = {0}, *l[4] = {b, b + 12, 0, 0}, *end = b + 20;
	b[12] = 0xc0; b[13] = 12;
	return dn_comp("a.b", end, 40, l, l + 4) == 5;
}

static int M72(void)
{
	char s[] = "u:x:99999999999999999999:0:0:0:0:0:0\n";
	FILE *f = fmemopen(s, sizeof s - 1, "r");
	struct spwd *p = fgetspent(f);
	return !p || p->sp_lstchg == LONG_MAX;
}

static int M75(void)
{
	return pthread_join(pthread_self(), 0) == EDEADLK;
}

static void *lock(void *m) { return (void *)(intptr_t)pthread_mutex_timedlock(m, &(struct timespec){1, 2000000000}); }
static int M77(void)
{
	pthread_mutexattr_t a;
	pthread_mutex_t m;
	pthread_t t;
	void *r;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_setprotocol(&a, PTHREAD_PRIO_INHERIT);
	pthread_mutex_init(&m, &a);
	pthread_mutex_lock(&m);
	pthread_create(&t, 0, lock, &m);
	pthread_join(t, &r);
	return (intptr_t)r == EINVAL;
}

static int M79(void)
{
	char path[64];
	snprintf(path, sizeof path, "/dev/shm/velc-short-%d", getpid());
	put(path, "", 0);
	sem_t *s = sem_open(path + 8, 0);
	unlink(path);
	return s == SEM_FAILED || !sem_trywait(s) || errno == EAGAIN;
}

static int M80(void)
{
	sem_t s;
	sem_init(&s, 0, 0);
	return sem_close(&s) == -1 && errno == EINVAL;
}

static int M93(void)
{
	setenv("K", "value-value-value-value", 1);
	char *s = getenv("K") - 2;
	putenv(s);
	for (int i = 0; i < 64; i++) memset(malloc(26), '#', 26);
	return getenv("K") && !strcmp(getenv("K"), "value-value-value-value");
}

/* The end of an operation can be seen before its queue is gone, and `close` does not wait for that. A
 * pipe with the number of the closed file is then read like that file, with a position. Many
 * operations that end together, and threads that ask for operations of another descriptor, make the
 * last worker slower. Still not every round hits the gap, so there are many, and some processes hit it
 * much less than others, so there are four. Each of them has to be right. */
static void *M104_ask(void *no) { for (;;) aio_cancel(999, 0); }
static int M104_rounds(void)
{
	time_t end = time(0) + 2;
	pthread_t t;
	for (int i = 0; i < 6; i++) if (pthread_create(&t, 0, M104_ask, 0)) _exit(9);
	do {
		int fd = open("/dev/null", O_RDONLY), p[2];
		char c[16] = {0};
		struct aiocb cb[16];
		for (int i = 0; i < 16; i++) {
			cb[i] = (struct aiocb){.aio_fildes = fd, .aio_buf = c + i, .aio_nbytes = 1, .aio_sigevent.sigev_notify = SIGEV_NONE};
			if (aio_read(cb + i)) _exit(9);
		}
		for (int i = 0; i < 16; i++) while (aio_error(cb + i) == EINPROGRESS);
		close(fd);
		for (int i = 0; i < 16; i++) if (aio_error(cb + i) || aio_return(cb + i)) _exit(9);
		if (pipe(p) || p[0] != fd || write(p[1], "x", 1) != 1) _exit(9);
		if (aio_read(cb)) _exit(9);
		while (aio_error(cb) == EINPROGRESS);
		if (aio_error(cb) || aio_return(cb) != 1 || *c != 'x') return 0;
		close(p[0]);
		close(p[1]);
	} while (time(0) < end);
	return 1;
}
static int M104(void)
{
	for (int i = 0; i < 4; i++) {
		int st;
		pid_t p = fork();
		if (!p) {
			alarm(20);
			_exit(M104_rounds() == 1 ? 0 : 1);
		}
		/* Only an answer counts. A process that a signal ends has not shown the bug. */
		if (p < 0 || waitpid(p, &st, 0) != p || !WIFEXITED(st) || WEXITSTATUS(st) > 1) _exit(9);
		if (st) return 0;
	}
	return 1;
}

/* The last member of a line with a 0 behind a comma is the empty one in front of the 0. */
static int M108_ends(const char *s, size_t n, int last)
{
	struct group *g = fgetgrent(fmemopen((void *)s, n, "r"));
	return g && !strcmp(g->gr_mem[0], "a") && !strcmp(g->gr_mem[last], "") && !g->gr_mem[last + 1];
}
/* A list of three pointers gets hundreds. */
static int M108(void)
{
	char s[1000] = "g:x:1:a,";
	for (int i = 9; i < 999; i++) s[i] = i & 1 ? 'b' : ',';
	s[999] = '\n';
	return M108_ends(s, sizeof s, 1);
}
/* Two commas side by side are counted as two members and make one, so there is room for the wrong one. */
static int M108_behind(void) { return M108_ends("g:x:1:a,,,\0,b\n", 14, 2); }

static const struct { const char *name; int (*f)(void); } all[] = {
#define C(n) {#n, n}
	C(M02), C(M05), C(M06), C(M19), C(M22), C(M23), C(M25), C(M26), C(M31), C(M32), C(M33), C(M34),
	C(M27), C(M27_users), C(M27_double), C(M27_long),
#if LDBL_MANT_DIG == 113
	C(M27_quad),
#endif
	C(M105), C(M105_double), C(M105_long), C(M105_wide),
	C(M106), C(M106_double), C(M106_flags), C(M106_scan_flags), C(M106_long), C(M106_wide), C(M107), C(M107_others),
	C(M36), C(M38), C(M41), C(M41_outside), C(M43), C(M47), C(M47_line), C(M49), C(M51), C(M52), C(M54), C(M55), C(M56),
	C(M57), C(M64), C(M65), C(M67), C(M72), C(M75), C(M77), C(M79),
	C(M80), C(M93), C(M99), C(M99_valid), C(M101), C(M104), C(M108), C(M108_behind),
	C(M100_repeat), C(M100_end), C(M98_0), C(M98_1), C(M98_2), C(M98_3), C(M98_4), C(M98_5),
};

int main(int argc, char **argv)
{
	setlocale(LC_ALL, "C.UTF-8");
	for (size_t i = 0; i < sizeof all / sizeof *all; i++) {
		if (argc > 1 && strcmp(argv[1], all[i].name)) {
			size_t n = strcspn(all[i].name, "_");
			if (strlen(argv[1]) != n || strncmp(argv[1], all[i].name, n)) continue;
		}
		int st;
		pid_t p = fork();
		if (p < 0) return 2;
		if (!p) {
			setrlimit(RLIMIT_CORE, &(struct rlimit){0, 0});
			alarm(all[i].f == M64 || all[i].f == M19 || all[i].f == M104 ? 100 : 10);
			_exit(all[i].f() == 1 ? 0 : 1);
		}
		while (waitpid(p, &st, 0) != p) if (errno != EINTR) return 2;
		if (WIFEXITED(st) && WEXITSTATUS(st) == 9) {
			fprintf(stderr, "%s: setup failed\n", all[i].name);
			return 9;
		}
		printf("%s %s", all[i].name, st ? "wrong" : "right");
		if (WIFSIGNALED(st)) printf(" signal %d", WTERMSIG(st));
		putchar('\n');
		fflush(stdout);
	}
}

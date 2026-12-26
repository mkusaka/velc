/* Message files that musl accepts although their headers or tables are
   unusual, plural rules, and formats of time from a locale file. */
#include "gaps.h"
#include <endian.h>
#include <langinfo.h>
#include <libintl.h>
#include <locale.h>
#include <nl_types.h>
#include <time.h>
#include <wchar.h>

struct pair { const char *key; size_t keys; const char *text; size_t texts; };
#define P(k, t) {k, sizeof k - 1, t, sizeof t - 1}
#define FORMS P("many\0manies", "f0\0f1\0f2\0f3\0f4\0f5\0f6\0f7\0f8")

static void save(const char *path, const void *data, size_t n)
{
	char dir[600];
	for (const char *p = path; (p = strchr(p, '/')); p++) snprintf(dir, sizeof dir, "%.*s", (int)(p - path), path), mkdir(dir, 0700);
	int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
	if (fd < 0 || write(fd, data, n) != (ssize_t)n) printf("cannot write %s %d\n", path, errno);
	close(fd);
}
static uint32_t order(uint32_t x, int swap) { return swap ? __builtin_bswap32(x) : x; }
/* The pairs stay in the order given. */
static size_t file(unsigned char *b, const struct pair *p, int n, uint32_t revision, int swap)
{
	uint32_t *w = (void *)b, at = 28 + 16 * n;
	uint32_t head[] = {0x950412de, revision, n, 28, 28 + 8 * n, 0, 0};
	for (int i = 0; i < 7; i++) w[i] = order(head[i], swap);
	for (int side = 0; side < 2; side++)
		for (int i = 0; i < n; i++) {
			size_t l = side ? p[i].texts : p[i].keys;
			w[7 + 2 * (side * n + i)] = order(l, swap), w[8 + 2 * (side * n + i)] = order(at, swap);
			memcpy(b + at, side ? p[i].text : p[i].key, l), b[at + l] = 0, at += l + 1;
		}
	return at;
}
static unsigned char image[20000];
static void mo(const char *path, const struct pair *p, int n, uint32_t revision, int swap)
{
	save(path, image, file(image, p, n, revision, swap));
}

static void rules(void)
{
	static const char *header[] = {"", "Plural-Forms: ", "Plural-Forms:nplurals=3; plural=n%3;", "Plural-Forms: nplurals=3;plural=n%3;",
		"Plural-Forms: nplurals=3 ; plural=n%3;", "Plural-Forms: \v\f\tnplurals=3; \v\f\r\n plural=n%3;", "Plural-Forms: nplurals=3; plural=n%3",
		"Plural-Forms: nplurals=3; plural = n%3;", "Plural-Forms: nplurals=3", "Plural-Forms: plural=n%3;", "Plural-Forms: x; plural=n%3;",
		"Plural-Forms: nplurals=INTEGER; plural=EXPRESSION;", "Plural-Forms: nplurals=0; plural=n%3;", "Plural-Forms: nplurals=; plural=0;",
		"Plural-Forms: nplurals= +3x; plural=n%3;", "Plural-Forms: nplurals=-1; plural=n%8;", "Plural-Forms: nplurals=99999999999999999999; plural=n%8;",
		"Plural-Forms: nplurals=4294967298; plural=n%4;", "Plural-Forms: nplurals=2147483648; plural=n%8;",
		"Plural-Forms: nplurals=2; plural=n%8;", "Plural-Forms: nplurals=1; plural=n%8;", "Plural-Forms: nplurals=3;\nplural=n%3;",
		"Plural-Forms: nplurals=\n3; plural=n%3;", "Plural-Forms: nplurals=3\n; plural=n%3;", "X: 1\nPlural-Forms: nplurals=3; plural=n%3;\nY: 2\n",
		"X\n\nPlural-Forms: nplurals=3; plural=n%3;", "XPlural-Forms: nplurals=3; plural=n%3;\n", "plural-forms: nplurals=3; plural=n%3;",
		"Plural-Forms: nplurals=3; plural=n%3;\nPlural-Forms: nplurals=3; plural=1;", "Plural-Forms:", "Plural-Forms"};
	static const char *rule[] = {"n==1||n/0;", "n==1&&n/(n-1);", "n==1?0:n/(n-1);", "n?1:0;", "n==1?0:n==2?1:2;", "n!=1;", "!n;", "!!n;", "!n+1;",
		"n>1;", "n>=2;", "n<2;", "n<=2;", "(n);", "((n%2));", "( n % 2 ) ;", "n%2 x;", "n%2:;", "n?1;", "n?1:;", ";", "18446744073709551615;",
		"18446744073709551614+3;", "18446744073709551616;", "1 1;", "n%10==1&&n%100!=11?0:n%10>=2&&n%10<=4&&(n%100<10||n%100>=20)?1:2;",
		"7-n;", "n*n;", "n - 1;", "3-2-1;", "2*3%4;", "1+2*3;", "n|1;", "n&1;", "n=1;", "1==1==1;", "2<3<1;", "0==1!=1;", "01;", "010;", "0x1;",
		"-1;", "n>>1;", "n%2;garbage", "n?n?1:2:3;", "n?1:n?2:3;", "1?2:3?4:5;", "(n;", "n);", "N;", "\v1\f;", "1||0&&0;", "1+1==2;", "!(n);", "!0!;"};
	enum { H = sizeof header / sizeof *header, E = sizeof rule / sizeof *rule };
	static const unsigned long count[] = {0, 1, 2, 3, 4, 5, 7, 11, 21, 101, -1UL, -2UL};
	for (int i = 0; i < H + E + 3; i++) {
		char text[4000], path[100], domain[20];
		if (i < H) strcpy(text, header[i]);
		else if (i < H + E) snprintf(text, sizeof text, "Plural-Forms: nplurals=8; plural=%s", rule[i - H]);
		else {
			int deep = (int[]){20, 45, 60}[i - H - E];
			strcpy(text, "Plural-Forms: nplurals=8; plural=");
			for (int k = 0; k < deep; k++) strcat(text, "(");
			strcat(text, "n");
			for (int k = 0; k < deep; k++) strcat(text, ")");
			strcat(text, ";");
		}
		struct pair p[] = {{"", 0, text, strlen(text)}, P("empty\0empties", "\0\0\0\0\0\0\0\0"), FORMS};
		snprintf(domain, sizeof domain, "rule%d", i), snprintf(path, sizeof path, "text/de/LC_MESSAGES/%s.mo", domain);
		mo(path, p, 3, 0, 0);
		bindtextdomain(domain, "text");
		printf("%d [%s]:", i, text);
		for (int k = 0; k < 12; k++) printf(" %s", dngettext(domain, "many", "none", count[k]));
		errno = 33;
		printf(" %s [%s] %d\n", dgettext(domain, "many"), dngettext(domain, "empty", "none", 0), errno);
	}
}

static void ask(const char *what, const char *domain)
{
	S(what, dgettext(domain, "many"));
	S(what, dngettext(domain, "many", "none", 1));
	S(what, dgettext(domain, "b"));
}
static void files(void)
{
	static const struct pair p[] = {P("", "X: y\n"), P("a", "A"), P("b", "B"), P("c", "C"), FORMS, P("z", "")};
	static const struct pair mixed[] = {P("c", "C"), P("b", "B"), P("many\0manies", "f0\0f1"), P("a", "A")};
	static const char *names[] = {"sub/name", ".", "..", "../LC_MESSAGES/up", "a.b", "", "sp ace"};
	char path[600], domain[300];
	for (int i = 0; i < 7; i++) {
		snprintf(path, sizeof path, "text/de/LC_MESSAGES/%s.mo", names[i]);
		mo(path, p, 6, 0, 0);
		bindtextdomain(names[i], "text");
		ask(names[i], names[i]);
	}
	for (int n = 250; n < 258; n++) {
		memset(domain, 'd', n), domain[n] = 0;
		snprintf(path, sizeof path, "text/de/LC_MESSAGES/%s.mo", domain);
		if (n <= 252) mo(path, p, 6, 0, 0);
		R("bind", !!bindtextdomain(domain, "text"));
		S("long", dgettext(domain, "b"));
	}
	static const uint32_t revision[] = {1, 0xffff, 0x10000, 0x20001, 0xffffffff};
	for (int i = 0; i < 10; i++) {
		snprintf(domain, sizeof domain, "revision%d", i), snprintf(path, sizeof path, "text/de/LC_MESSAGES/%s.mo", domain);
		mo(path, p, 6, revision[i / 2], i & 1);
		bindtextdomain(domain, "text");
		ask(domain, domain);
	}
	/* Files that do not hold together, in front of a good one. */
	for (int i = 0; i < 24; i++) {
		size_t n = file(image, i == 23 ? mixed : p, i == 23 ? 4 : 6, 0, 0);
		uint32_t *w = (void *)image;
		switch (i) {
		case 0: n = 0; break;
		case 1: n = 21; break;
		case 2: n = 64; break;
		case 3: w[0] = 0x12345678; break;
		case 4: w[2] = 2; break; /* musl does not return for 0 */
		case 5: w[2] = n / 4; break;
		case 6: w[2] = n; break;
		case 7: w[3] = 29; break;
		case 8: w[4] = 30; break;
		case 9: w[3] = n; break;
		case 10: w[4] = -4; break;
		case 11: n -= 1; break;
		case 12: w[7 + 2 * 3] = 99999; break;
		case 13: w[7 + 2 * 3 + 1] = 99999; break;
		case 14: w[7 + 2 * 3]--; break;
		case 15: w[7 + 2 * (6 + 4)] = -1; break;
		case 16: w[7 + 2 * (6 + 4)]--; break;
		case 17: w[7 + 2 * (6 + 4) + 1] = n; break;
		case 18: w[2] = 5; break;
		case 19: w[2] = 1; break;
		case 20: memset(image, 0, n), w[2] = 1; break;
		case 21: memset(image, 'x', n); break;
		case 22: n = 5000; break;
		}
		snprintf(domain, sizeof domain, "broken%d", i);
		snprintf(path, sizeof path, "text/de_DE/LC_MESSAGES/%s.mo", domain);
		save(path, image, n);
		snprintf(path, sizeof path, "text/de/LC_MESSAGES/%s.mo", domain);
		mo(path, (struct pair[]){P("a", "good a"), P("b", "good b"), P("many\0manies", "good\0goods")}, 3, 0, 0);
		bindtextdomain(domain, "text");
		ask(domain, domain);
		S("a", dgettext(domain, "a"));
		S("z", dgettext(domain, "z"));
	}
	/* A directory in place of the first file. */
	mkdir("text/de_DE/LC_MESSAGES/place.mo", 0700);
	mo("text/de/LC_MESSAGES/place.mo", p, 6, 0, 0);
	bindtextdomain("place", "text");
	ask("place", "place");
}

static void times(void)
{
	static char day[] = "ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd", month[] = "mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm";
	const struct pair odd[] = {{"%H:%M:%S", 8, "%r", 2}, {"%I:%M:%S %p", 11, "%T,%p", 5}, {"%a %b %e %T %Y", 14, "%x;%X", 5}, {"%m/%d/%y", 8, "%D", 2}};
	setenv("MUSL_LOCPATH", "names", 1);
	for (int k = 20; k < 60; k += 3) {
		char name[20], path[40], b[400] = "";
		wchar_t w[400] = L"";
		const struct pair p[] = {{"AM", 2, month, k}, {"Jan", 3, month, k - 10}, {"Sun", 3, day, k}};
		snprintf(name, sizeof name, "l%d", k), snprintf(path, sizeof path, "names/%s", name);
		mo(path, p, 3, 0, 0);
		setlocale(LC_TIME, name);
		struct tm t = {.tm_mday = 1};
		size_t n = strftime(b, sizeof b, "<%c>", &t);
		printf("%s %zu %s\n", name, n, b);
		n = strftime(b, sizeof b, "<%r>", &t);
		printf("%s %zu %s\n", name, n, b);
		n = strftime(b, 90, "<%c>", &t);
		printf("%s %zu\n", name, n);
		n = wcsftime(w, 400, L"<%c|%r>", &t);
		printf("%s %zu %ls\n", name, n, w);
	}
	mo("names/odd", odd, 4, 0, 0);
	setlocale(LC_TIME, "odd");
	static const char *const format[] = {"%c", "%x", "%X", "%r", "%c%%", " %c", "%X%X"};
	for (int i = 0; i < 7; i++) {
		struct tm t = {0};
		char b[200] = "";
		static const char *const text[] = {"12/31/99;23:59:58,PM", "12/31/99", "23:59:58,PM", "11:59:58,AM", "12/31/99;01:02:03,AM%",
			"\t1/2/3;4:5:6,am", "1:1:1,AM2:2:2,PM"};
		const char *r = strptime(text[i], format[i], &t);
		printf("%s: %d %d-%d-%d %d:%d:%d\n", format[i], r ? (int)(r - text[i]) : -1, t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec);
		size_t n = strftime(b, sizeof b, format[i], &t);
		printf("%zu %s\n", n, b);
	}
}

/* Formats of a locale that name each other. musl puts what a nested format
   gives into 100 bytes and stops there. */
static void one_locale(const char *name, const char *const text[4])
{
	static const char *const key[] = {"%a %b %e %T %Y", "%m/%d/%y", "%H:%M:%S", "%I:%M:%S %p"};
	static const char *const format[] = {"<%c>", "<%x>", "<%X>", "<%r>", "%c%c", "%110c", "%+7x"};
	struct pair p[4];
	char path[40];
	int n = 0;
	for (int i = 0; i < 4; i++) if (text[i]) p[n++] = (struct pair){key[i], strlen(key[i]), text[i], strlen(text[i])};
	/* The table is sorted by key. */
	for (int i = 0; i < n; i++) for (int k = i + 1; k < n; k++) if (strcmp(p[k].key, p[i].key) < 0) {
		struct pair t = p[i];
		p[i] = p[k], p[k] = t;
	}
	snprintf(path, sizeof path, "names/%s", name);
	mo(path, p, n, 0, 0);
	printf("%s %d\n", name, !!setlocale(LC_TIME, name));
	for (int i = 0; i < 7; i++) {
		struct tm t = {.tm_year = 99, .tm_mon = 11, .tm_mday = 31, .tm_hour = 23, .tm_min = 59, .tm_sec = 58, .tm_wday = 5};
		char b[300] = "";
		wchar_t w[300] = L"", f[10];
		mbstowcs(f, format[i], 10);
		size_t r = strftime(b, sizeof b, format[i], &t);
		printf("%s %zu [%s]", format[i], r, b);
		r = wcsftime(w, 300, f, &t);
		printf(" %zu [%ls]", r, w);
		r = strftime(b, 9, format[i], &t);
		printf(" %zu\n", r);
	}
}
#define FULL "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
static void chains(void)
{
	/* The formats of %c, %x, %X and %r, in this order. */
	static const char *const text[][4] = {
		{"c%r", "%Y", "X%x", "r%X"}, {"%x", "%X", "%r", "%I"}, {"%x%X%r", "%X%r", "%r%r", "%p"}, {"%10x", "%+9X", "%_r", "%-H"},
		{"%x %r", 0, 0, "%X"}, {"%r|%r", "%r|%r", 0, "%X|%X"},
		/* These name themselves behind a place that musl does not reach. */
		{FULL "%c", "x", "X", "r"}, {"%x%c", FULL, "X", "r"}, {"%Q%c", "%X%Q%x", "%", "%c"}, {"%x%c", "%r", "%c", "%Q"},
		{FULL "%x", FULL "%X", FULL "%r", FULL "%c"},
	};
	setenv("MUSL_LOCPATH", "names", 1);
	for (int i = 0; i < sizeof text / sizeof *text; i++) {
		char name[20];
		snprintf(name, sizeof name, "chain%d", i);
		one_locale(name, text[i]);
	}
}
/* Here musl calls itself until the stack ends, so run.py knows the answer. */
static void circles(void)
{
	static const char *const text[][4] = {
		{"%c", "%x", "%X", "%r"}, {"c%x", "x%X", "X%r", "r%c"}, {"%x", "%c", "%H", "%r"},
	};
	setenv("MUSL_LOCPATH", "names", 1);
	for (int i = 0; i < sizeof text / sizeof *text; i++) {
		char name[20];
		snprintf(name, sizeof name, "circle%d", i);
		one_locale(name, text[i]);
	}
}

/* Catalogues whose tables are not in the usual order. */
static void catalogues(void)
{
	static const char text[] = "zero\0one\0two";
	for (int layout = 0; layout < 6; layout++) {
		uint32_t w[60] = {0};
		int strings = layout & 1 ? 24 : 24 + 36, messages = layout & 1 ? 24 + 16 : 24, end = 24 + 36 + 16;
		if (layout == 2) strings += 8, end += 8;
		if (layout == 3) messages += 12, end += 12;
		if (layout == 4) strings = messages, end = messages + 36;
		if (layout == 5) strings = 0;
		uint32_t head[] = {0xff88ff89, 2, end, messages, strings, 1, 2, 0, 2, 1, 2};
		memcpy(w, head, sizeof head);
		if (layout != 4) memcpy((char *)w + 20 + strings, text, sizeof text);
		uint32_t rows[] = {1, 4, 0, 2, 3, 5, 5, 3, 9};
		memcpy((char *)w + 20 + messages, rows, sizeof rows);
		for (int i = 0; i < 60; i++) if (i < 5 + end / 4 && !(layout != 4 && 4 * i >= 20 + strings && 4 * i < 20 + strings + 16)) w[i] = htobe32(w[i]);
		save("./messages.cat", w, 20 + end);
		nl_catd c = catopen("./messages.cat", 0);
		printf("layout %d %d:", layout, c != (nl_catd)-1);
		if (c == (nl_catd)-1) { puts(""); continue; }
		for (int set = 0; set < 4; set++) for (int m = 0; m < 7; m++) printf(" %s", catgets(c, set, m, "-"));
		printf(" %d\n", catclose(c));
	}
}

int main(int argc, char **argv)
{
	if (argc > 1) {
		setlocale(LC_ALL, "C.UTF-8");
		circles();
		return 0;
	}
	setlocale(LC_ALL, "de_DE.UTF-8@euro");
	rules();
	files();
	setlocale(LC_ALL, "C.UTF-8");
	times();
	chains();
	catalogues();
	return 0;
}

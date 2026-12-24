/* Names, category maps and locale objects. Pointers are never printed; only
 * their relations are. */
#define _GNU_SOURCE
#include <errno.h>
#include <langinfo.h>
#include <locale.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>

static const char *names[] = {
	"pt_BR", "ptb", "C", "POSIX", "C.UTF-8", "en_US.UTF-8", "", "xx", "a/b", "/abs", ".x", ".", "C.utf8", "c",
	"C;pt_BR;C;C;C;C", "pt_BR;de_DE", "de_DE;", ";", ";;fr", "x;y;z;x;y;z", "x;y;z;x;y;z;extra",
	"12345678901234567890123", "123456789012345678901234", "a;123456789012345678901234;b", "123456789012345678901234;b",
	"C.UTF-8;C;C;C;C;C", "C.UTF-8;C.UTF-8", "de_DE@euro", "ja_JP.eucJP", "with space", "\xc3\xa9", "two", "broken", "empty", 0,
};
static const char *text(const char *s) { return s ? s : "(null)"; }
static void state(void)
{
	mbstate_t st = {0};
	wchar_t w = 0;
	size_t n = mbrtowc(&w, "\xc3\xa9", 2, &st);
	printf(" all=%s mb=%d code=%s n=%zd w=%x\n", text(setlocale(LC_ALL, 0)), (int)MB_CUR_MAX,
		nl_langinfo(CODESET), (ssize_t)n, (unsigned)w);
}
static void object(const char *what, locale_t l)
{
	printf("%s:", what);
	if (!l) { printf(" null errno %d\n", errno); return; }
	printf(" code %s", nl_langinfo_l(CODESET, l));
	for (int c = 0; c < 6; c++) printf(" %s", nl_langinfo_l(_NL_LOCALE_NAME(c), l));
	locale_t old = uselocale(l);
	printf(" mb %d old %s same %d\n", (int)MB_CUR_MAX, old == LC_GLOBAL_LOCALE ? "global" : "other", uselocale(0) == l);
	uselocale(old);
}
static void *child(void *arg)
{
	printf("child: %d", uselocale(0) == LC_GLOBAL_LOCALE);
	state();
	uselocale(arg);
	printf("child selected: %d %s\n", (int)MB_CUR_MAX, nl_langinfo(_NL_LOCALE_NAME(LC_TIME)));
	return 0;
}
int main(void)
{
	printf("initial"); state();
	for (int c = -1; c <= 7; c++) for (int i = 0; names[i]; i++) {
		errno = 0;
		const char *r = setlocale(c, names[i]);
		printf("%d [%s] -> %s errno %d", c, names[i], text(r), errno);
		printf(" again %s", text(setlocale(c, 0)));
		state();
	}
	/* A saved description restores the same state. */
	setlocale(LC_ALL, "C");
	setlocale(LC_TIME, "fr"); setlocale(LC_CTYPE, "ja_JP");
	char *saved = strdup(setlocale(LC_ALL, 0));
	setlocale(LC_ALL, "C"); state();
	printf("restore %s", text(setlocale(LC_ALL, saved))); state();
	printf("stable %d\n", setlocale(LC_TIME, 0) == setlocale(LC_TIME, "fr"));

	static const int masks[] = { 0, LC_CTYPE_MASK, LC_TIME_MASK, LC_MESSAGES_MASK | LC_CTYPE_MASK, LC_ALL_MASK, 63, -1, 1 << 6 };
	locale_t c = newlocale(LC_ALL_MASK, "C", 0), u = newlocale(LC_ALL_MASK, "C.UTF-8", 0);
	printf("builtin %d %d\n", c == newlocale(LC_ALL_MASK, "POSIX", 0), u == newlocale(LC_ALL_MASK, "C.UTF-8", 0));
	for (size_t m = 0; m < sizeof masks / sizeof *masks; m++) for (int i = 0; names[i]; i++) {
		char what[128];
		errno = 0;
		locale_t a = newlocale(masks[m], names[i], 0);
		snprintf(what, sizeof what, "new %d [%s] c %d u %d", masks[m], names[i], a == c, a == u); object(what, a);
		locale_t b = newlocale(masks[m], names[i], u);
		snprintf(what, sizeof what, "on utf8 c %d u %d a %d", b == c, b == u, b == a); object(what, b);
		locale_t d = duplocale(b);
		locale_t e = newlocale(LC_TIME_MASK, "zz", d);
		snprintf(what, sizeof what, "in place %d fresh %d", e == d, d != b); object(what, e);
		freelocale(e);
		if (b != c && b != u) freelocale(b);
		if (a != b && a != c && a != u) freelocale(a);
	}
	setlocale(LC_ALL, "C"); setlocale(LC_TIME, "sv");
	locale_t g = duplocale(LC_GLOBAL_LOCALE);
	object("copy of global", g);
	setlocale(LC_TIME, "nb"); object("copy is independent", g);
	pthread_t t;
	uselocale(u); fflush(stdout);
	pthread_create(&t, 0, child, g); pthread_join(t, 0);
	printf("parent %d %d\n", uselocale(0) == u, (int)MB_CUR_MAX); fflush(stdout);
	if (!fork()) { printf("forked %d", uselocale(0) == u); setlocale(LC_ALL, "sk"); state(); fflush(stdout); _exit(0); }
	int s; wait(&s);
	printf("status %x", s); state();
	return 0;
}

/* Message files: catopen and catgets, and gettext with plural rules. All files
 * are well formed; what each side makes of others differs by intention. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <libintl.h>
#include <locale.h>
#include <nl_types.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static char dir[] = "/tmp/gapXXXXXX";
static uint32_t seed = 1;
static unsigned any(unsigned n) { seed = seed * 1103515245 + 12345; return (seed >> 16) % n; }

static void store(const char *name, const void *data, size_t n)
{
	char path[6000];
	snprintf(path, sizeof path, "%s/%s", dir, name);
	int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY, 0600);
	if (fd < 0 || write(fd, data, n) != (ssize_t)n) printf("store %s: %d\n", name, errno);
	close(fd);
}

/* An expression of the grammar without a division by something that may be 0. */
static void rule(char *out, int depth)
{
	static const char *op[] = { "||", "&&", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", " % ", " / " };
	char a[2000], b[2000], c[2000];
	switch (depth ? any(8) : any(2)) {
	case 0: strcpy(out, "n"); return;
	case 1: sprintf(out, "%u", any(12)); return;
	case 2: rule(a, depth - 1); sprintf(out, "!(%s)", a); return;
	case 3: rule(a, depth - 1); rule(b, depth - 1); rule(c, depth - 1); sprintf(out, "(%s ? %s : %s)", a, b, c); return;
	default:
		rule(a, depth - 1);
		unsigned k = any(13);
		if (k > 10) sprintf(b, "%u", 1 + any(9)); else rule(b, depth - 1);
		sprintf(out, any(2) ? "%s%s%s" : "(%s%s %s)", a, op[k], b);
	}
}

/* `n` sorted keys and their texts. */
static void mo(const char *name, int n, char **key, size_t *klen, char **text, size_t *tlen)
{
	static uint32_t image[40000];
	uint32_t at = 28 + 16 * n;
	uint32_t head[] = { 0x950412de, 0, n, 28, 28 + 8 * n, 0, at };
	memcpy(image, head, sizeof head);
	for (int side = 0; side < 2; side++) for (int i = 0; i < n; i++) {
		size_t len = side ? tlen[i] : klen[i];
		image[7 + 2 * (side * n + i)] = len;
		image[8 + 2 * (side * n + i)] = at;
		memcpy((char *)image + at, side ? text[i] : key[i], len + 1);
		at += len + 1;
	}
	store(name, image, at);
}

static void plurals(void)
{
	char path[100], forms[] = "zero\0one\0two\0three\0four", text[5000], expr[4000], domain[20];
	char *key[] = { "", "word" }, *value[] = { text, forms };
	snprintf(path, sizeof path, "%s/C", dir); mkdir(path, 0700);
	snprintf(path, sizeof path, "%s/C/LC_CTYPE", dir); mkdir(path, 0700);
	for (int i = 0; i < 400; i++) {
		rule(expr, any(5));
		snprintf(text, sizeof text, "%sPlural-Forms:%snplurals=5;%splural=(%s)%%5;\n", i % 3 ? "A: b\nC: d\n" : "",
			i % 2 ? " " : "", i % 5 ? " " : "\t", expr);
		size_t k[] = { 0, 4 }, t[] = { strlen(text), sizeof forms - 1 };
		snprintf(domain, sizeof domain, "d%d", i);
		snprintf(path, sizeof path, "C/LC_CTYPE/%s.mo", domain);
		mo(path, 2, key, k, value, t);
		bindtextdomain(domain, dir);
		printf("P %s:", expr);
		for (unsigned long n = 0; n < 25; n++) printf(" %.2s", dcngettext(domain, "word", "WORDS", n, LC_CTYPE));
		errno = 7;
		printf(" %.2s %.2s %d\n", dcngettext(domain, "word", "WORDS", -1UL, LC_CTYPE), dcgettext(domain, "word", LC_CTYPE), errno);
	}
}

static void keys(void)
{
	enum { N = 300 };
	static char k[N][8], t[N][12];
	char *key[N], *text[N];
	size_t kl[N], tl[N];
	for (int i = 0; i < N; i++) {
		kl[i] = sprintf(k[i], "k%04d", 2 * i); tl[i] = sprintf(t[i], "text %d", i);
		key[i] = k[i]; text[i] = t[i];
	}
	mo("C/LC_CTYPE/keys.mo", N, key, kl, text, tl);
	printf("K %d\n", !strcmp(bindtextdomain("keys", dir), dir));
	for (int i = -1; i < 2 * N + 1; i++) {
		char q[16]; sprintf(q, "k%04d", i);
		printf("K %s %s|%s\n", q, dcgettext("keys", q, LC_CTYPE), dcngettext("keys", q, "many", 1, LC_CTYPE));
	}
	/* Domains, their directories, and going back to an earlier one. */
	char other[100]; snprintf(other, sizeof other, "%s/other", dir);
	printf("B %d\n", !strcmp(bindtextdomain("keys", other), other));
	printf("B %s\n", dcgettext("keys", "k0004", LC_CTYPE));
	printf("B %d\n", !strcmp(bindtextdomain("keys", dir), dir));
	printf("B %s %d\n", dcgettext("keys", "k0004", LC_CTYPE), !strcmp(bindtextdomain("keys", 0), dir));
	static const char *bad[] = { "", ".", "..", "a/b", "nobody" };
	for (int i = 0; i < 5; i++) printf("B %s: %d %s\n", bad[i], !!bindtextdomain(bad[i], 0), dcgettext(bad[i], "k0004", LC_CTYPE));
	for (int n = 254; n < 258; n++) {
		char name[300]; memset(name, 'x', n); name[n] = 0; errno = 0;
		char *r = bindtextdomain(name, dir); printf("B name %d %d %d %s\n", n, !!r, errno, dcgettext(name, "k0004", LC_CTYPE));
	}
	for (int n = 4094; n < 4097; n++) {
		static char name[5000]; memset(name, 'x', n); name[n] = 0; errno = 0;
		char *r = bindtextdomain("long", name); printf("B dir %d %d %d %s\n", n, !!r, errno, dcgettext("long", "k0004", LC_CTYPE));
	}
}

static void be(unsigned char *p, uint32_t v) { p[0] = v >> 24; p[1] = v >> 16; p[2] = v >> 8; p[3] = v; }

/* Sets 1, 3, 5... with messages 2, 5, 8... */
static void cat(const char *name, int sets, int per)
{
	static unsigned char f[200000];
	uint32_t messages = 12 * sets, strings = messages + 12 * sets * per, at = 0;
	for (int s = 0; s < sets; s++) {
		be(f + 20 + 12 * s, 2 * s + 1); be(f + 24 + 12 * s, per); be(f + 28 + 12 * s, s * per);
		for (int m = 0; m < per; m++) {
			unsigned char *row = f + 20 + messages + 12 * (s * per + m);
			int len = sprintf((char *)f + 20 + strings + at, "%s %d.%d", name, s, m);
			be(row, 3 * m + 2); be(row + 4, len + 1); be(row + 8, at);
			at += len + 1;
		}
	}
	be(f, 0xff88ff89); be(f + 4, sets); be(f + 8, strings + at); be(f + 12, messages); be(f + 16, strings);
	store(name, f, 20 + strings + at);
}

static void show(const char *what, const char *name, int flag)
{
	errno = 0;
	nl_catd c = catopen(name, flag);
	printf("O %s %s %d: %d %d", what, strlen(name) > 40 ? "long" : name, flag, c != (nl_catd)-1, errno);
	if (c != (nl_catd)-1) { printf(" %s", catgets(c, 1, 2, "none")); printf(" %d", catclose(c)); }
	printf("\n");
}

static void catalogs(void)
{
	char path[200];
	cat("one", 7, 9); cat("ja", 1, 1); cat("JP", 1, 2); cat("ja_JP.X@m", 2, 1); cat("UTF-8", 1, 1); cat("%", 1, 1); cat("one.cat", 3, 1);
	snprintf(path, sizeof path, "%s/one", dir);
	nl_catd c = catopen(path, 0);
	for (int s = -1; s < 16; s++) for (int m = -1; m < 31; m++) {
		errno = 0;
		char *r = catgets(c, s, m, "none");
		printf("C %d %d %s", s, m, r); printf(" %d\n", errno);
	}
	printf("C %d\n", catclose(c));
	chdir(dir);
	static const char *paths[] = { "", ":", "::", "%N", ":%N.cat", "%N.cat:%N", "%l", "%t", "%L", "%c", "%%", "%", "%:%N", "%x:%N", "a%x%N:%N.cat",
		"%N%", "no/%N:/%N:%N", "%N%N%N", "%N:", "no:", "%N.%l", "./%N", "./././%N", "%l%t%c%%%L" };
	static const char *langs[] = { 0, "", "ja", "ja_JP.X@m", "ja@m_JP", "_JP", "ja_", ".x_y", "@", "ja.X_JP" };
	static char big[5000]; memset(big, '/', 4999);
	for (size_t p = 0; p < sizeof paths / sizeof *paths; p++) for (size_t l = 0; l < sizeof langs / sizeof *langs; l++) {
		setenv("NLSPATH", paths[p], 1);
		if (langs[l]) setenv("LANG", langs[l], 1); else unsetenv("LANG");
		char what[100]; snprintf(what, sizeof what, "%s [%s]", paths[p], langs[l] ? langs[l] : "-");
		show(what, "one", 0); show(what, "", 0); if (!l) show(what, "one", 1);
	}
	/* The longest path that fits, and longer ones before one that fits. */
	setenv("LANG", "one", 1);
	for (int n = 4080; n < 4100; n++) {
		static char list[6000]; int k = sprintf(list, "./");
		memset(list + k, '/', n); strcpy(list + k + n, "%L"); setenv("NLSPATH", list, 1); show("fill", "one", 0);
		strcat(list, ":%L.cat"); setenv("NLSPATH", list, 1); show("fill, next", "one", 0);
	}
	setenv("NLSPATH", "%L%N:%L", 1); show("name", big + 900, 0);
	setenv("NLSPATH", "%N%L:%L", 1); show("name", "none", 0);
	unsetenv("NLSPATH"); show("unset", "one", 0); show("unset", "./one", 0); show("unset", "./absent", 0); show("unset", ".", 0); show("unset", "./", 0);
}

int main(void)
{
	mkdtemp(dir);
	printf("%s\n", setlocale(LC_CTYPE, "C.UTF-8"));
	plurals(); keys(); catalogs();
	char cmd[100]; snprintf(cmd, sizeof cmd, "/bin/rm -rf %s", dir);
	fflush(stdout);
	return system(cmd);
}

/* glob over a fixture tree: every short pattern of an alphabet with every
   combination of flags, then unreadable directories, callbacks and tilde. */
#include "gaps.h"
#include <glob.h>

static unsigned long long hash;
static void mix(const char *s) { for (; *s; s++) hash = (hash ^ (unsigned char)*s) * 1099511628211u; hash = (hash ^ 1) * 1099511628211u; }
static int calls, stop_at;
static int show(const char *path, int e) { printf("  callback [%s] %d\n", path, e); return ++calls == stop_at; }
static int byname(const void *a, const void *b) { return strcmp(*(char **)a, *(char **)b); }

static void all(const char *pattern, int flags, int (*cb)(const char *, int))
{
	glob_t g = {.gl_offs = 2};
	int r = glob(pattern, flags, cb, &g);
	printf("glob [%s] %x = %d", pattern, flags, r);
	if (r == GLOB_NOSPACE) { printf("\n"); return; }
	if (g.gl_pathv) {
		size_t at = flags & GLOB_DOOFFS ? 2 : 0;
		if (flags & GLOB_NOSORT) qsort(g.gl_pathv + at, g.gl_pathc, sizeof(char *), byname);
		printf(" offs %zu", g.gl_offs);
		for (size_t i = 0; i < at; i++) printf(" %s", g.gl_pathv[i] ? "set" : "null");
		for (size_t i = 0; i < g.gl_pathc; i++) printf(" [%s]", g.gl_pathv[at + i]);
		printf(" end %d", !g.gl_pathv[at + g.gl_pathc]);
	}
	printf(" count %zu\n", g.gl_pathc);
	globfree(&g);
	printf("  freed %zu %d\n", g.gl_pathc, !g.gl_pathv);
}

int main(void)
{
	char root[] = "/tmp/gapXXXXXX";
	/* One level down, because ".." is part of some results. */
	if (!mkdtemp(root) || chdir(root) || mkdir("in", 0755) || chdir("in")) return 9;
	static const char *dirs[] = {"a", "a/a", "a/b", "b", ".h", ".h/a", "a/.a", "x[", "sh"};
	static const char *files[] = {"ab", "a/ab", "a/a/a", "b/a", ".a", "[a]", "a\\b", "*", "b/*", "x[/a", "x[/a]", "sh/a"};
	for (size_t i = 0; i < sizeof dirs / sizeof *dirs; i++) mkdir(dirs[i], 0755);
	for (size_t i = 0; i < sizeof files / sizeof *files; i++) put(files[i], "");
	symlink("a", "la"); symlink("gone", "lg"); symlink("ab", "lf"); symlink("loop", "loop"); symlink("../a", "b/la");

	/* Patterns of up to four bytes; one line for each first two bytes. */
	static const char alphabet[] = "a.*?/[]\\bl";
	static const int kinds[] = {0, GLOB_MARK, GLOB_NOESCAPE, GLOB_PERIOD, GLOB_PERIOD | GLOB_MARK, GLOB_NOCHECK | GLOB_ERR, GLOB_DOOFFS | GLOB_NOESCAPE | GLOB_MARK};
	int n = sizeof alphabet - 1;
	for (size_t k = 0; k < sizeof kinds / sizeof *kinds; k++)
	for (int two = 0; two < n * n; two++) {
		hash = 1469598103934665603u; long found = 0;
		for (int rest = 0; rest < (n + 1) * (n + 1); rest++) {
			char p[5] = {alphabet[two / n], alphabet[two % n]};
			int c = rest / (n + 1), d = rest % (n + 1);
			if (!c && d) continue;
			if (c) p[2] = alphabet[c - 1];
			if (d) p[3] = alphabet[d - 1];
			/* The root of this machine is no fixture. */
			if (p[0] == '/' || (p[0] == '\\' && p[1] == '/') || strstr(p, "..")) continue;
			glob_t g = {.gl_offs = 1};
			int r = glob(p, kinds[k], 0, &g);
			char num[32]; snprintf(num, sizeof num, "%d %zu", r, g.gl_pathc); mix(p); mix(num);
			size_t at = kinds[k] & GLOB_DOOFFS ? 1 : 0;
			if (g.gl_pathv) for (size_t i = 0; i < g.gl_pathc; i++) { mix(g.gl_pathv[at + i]); found++; }
			globfree(&g);
		}
		printf("sweep %x %c%c %ld %llx\n", kinds[k], alphabet[two / n], alphabet[two % n], found, hash);
	}

	static const char *named[] = {"", "*", ".*", "*/", "*/*", "*/.*", "*//*", "a/*/a", "a/./*", "a/../*", "./*", "*\\/a", "*\\\\/a", "a\\/*", "a\\", "a/b\\", "*\\", "[a", "[a/b", "[a/]*", "x[/*", "x[/a]", "x\\[/*",
		"[\\]a]*", "l*", "l*/", "la/*", "lg", "lg/", "lf/", "loop", "loop/*", "none", "none/*", "ab/", "ab/*", "*b/", "\\a\\b", "a\\\\b", "[[]a]", ".h/*", ".[!.]*", "*/../a", ".*/a", "**/a", "\303*", "*/a/a", "a//", "a///*", "~", "~/a"};
	static const int flags[] = {0, GLOB_MARK, GLOB_NOSORT, GLOB_NOCHECK, GLOB_NOESCAPE, GLOB_PERIOD, GLOB_DOOFFS, GLOB_ERR, GLOB_NOCHECK | GLOB_DOOFFS | GLOB_MARK};
	for (size_t i = 0; i < sizeof named / sizeof *named; i++)
		for (size_t k = 0; k < sizeof flags / sizeof *flags; k++) all(named[i], flags[k], show);

	/* GLOB_APPEND, with failures between, and a callback that stops. */
	glob_t g = {.gl_offs = 3};
	R("first", glob("b*", GLOB_DOOFFS, 0, &g)); R("append", glob("a*", GLOB_DOOFFS | GLOB_APPEND, 0, &g)); R("append none", glob("none", GLOB_DOOFFS | GLOB_APPEND, 0, &g));
	R("append nocheck", glob("none", GLOB_DOOFFS | GLOB_APPEND | GLOB_NOCHECK, 0, &g)); R("append empty", glob("", GLOB_DOOFFS | GLOB_APPEND, 0, &g));
	for (size_t i = 0; i <= 3 + g.gl_pathc; i++) printf("slot %zu %s\n", i, g.gl_pathv[i] ? g.gl_pathv[i] : "null");
	globfree(&g);
	for (stop_at = 0; stop_at < 4; stop_at++) { calls = 0; printf("stop at %d\n", stop_at); all("*/*", 0, show); all("*/*", GLOB_ERR | GLOB_NOCHECK, show); all("loop/a", 0, show); all("*/a/", GLOB_NOCHECK, show); }

	/* No descriptor for the second directory; long names and paths. */
	stop_at = 0; int low = dup(0), n0 = 0, held[2048]; while (n0 < 2048 && (held[n0] = dup(0)) >= 0) n0++;
	close(held[--n0]); fflush(stdout); all("*/a*", 0, show); all("*/a*", GLOB_ERR, show); while (n0) close(held[--n0]); close(low);
	static char big[9000];
	for (int len = 4090; len < 4102; len++) {
		memset(big, 'a', len); big[len] = 0; glob_t h = {0}; R("long literal", glob(big, GLOB_NOCHECK, 0, &h)); printf("count %zu\n", h.gl_pathc); globfree(&h);
		memset(big, '/', len); memcpy(big, "a", 1); memcpy(big + len, "a*", 3); int r = glob(big, 0, 0, &h); printf("long path %d %zu\n", r, r ? 0 : h.gl_pathc); globfree(&h);
		memset(big, 'c', len); big[0] = '['; memcpy(big + len, "a]", 3); r = glob(big, 0, 0, &h); printf("long bracket %d %zu\n", r, r ? 0 : h.gl_pathc); globfree(&h);
		big[len] = 0; r = glob(big, 0, 0, &h); printf("open bracket %d\n", r); globfree(&h);
	}

	/* Tilde: HOME, no HOME, users, a home that is too long. */
	static const char *tilde[] = {"~", "~/", "~/a", "~/a*", "~/none", "~root", "~root/", "~nobodyhere", "~nobodyhere/a", "a~", "~\\/a", "~//a"};
	for (int home = 0; home < 3; home++) {
		if (home == 0) setenv("HOME", "../in", 1); else if (home == 1) unsetenv("HOME"); else { memset(big, '/', 4095); big[4095] = 0; setenv("HOME", big, 1); }
		for (size_t i = 0; i < sizeof tilde / sizeof *tilde; i++) for (int k = 0; k < 4; k++) {
			static const int f[] = {GLOB_TILDE, GLOB_TILDE_CHECK, GLOB_TILDE | GLOB_NOCHECK, GLOB_TILDE_CHECK | GLOB_NOCHECK | GLOB_MARK};
			if (home == 1 && tilde[i][0] == '~' && (tilde[i][1] == 0 || tilde[i][1] == '/' || tilde[i][1] == '\\')) { glob_t h = {0}; int r = glob(tilde[i], f[k], 0, &h); printf("no HOME %d %zu\n", r, r ? 0 : h.gl_pathc); globfree(&h); continue; }
			printf("home %d ", home); all(tilde[i], f[k], show);
		}
	}
	for (int len = 4092; len < 4097; len++) { memset(big, '/', len); big[len] = 0; setenv("HOME", big, 1); glob_t h = {0}; int r = glob("~", GLOB_TILDE, 0, &h); printf("home of %d: %d\n", len, r); globfree(&h); r = glob("~/", GLOB_TILDE, 0, &h); printf("home of %d with slash: %d\n", len, r); globfree(&h); }
	chdir("/"); char cmd[64]; snprintf(cmd, sizeof cmd, "rm -r %s", root); return system(cmd) != 0;
}

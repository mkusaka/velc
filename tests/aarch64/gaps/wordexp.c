#include "gaps.h"
#include <wordexp.h>

static void sigchld(int s) { (void)s; }
static void show(const char *text, int flags, wordexp_t *w)
{
	errno = 0;
	int r = wordexp(text, w, flags);
	printf("[%s] %x = %d errno %d c %zu", text, flags, r, errno, w->we_wordc);
	if (r == 0 || r == WRDE_NOSPACE)
		for (size_t i = 0; w->we_wordv && i <= w->we_wordc + w->we_offs * !!(flags & WRDE_DOOFFS); i++)
			printf(" <%s>", w->we_wordv[i] ? w->we_wordv[i] : "null");
	printf("\n");
}

int main(void)
{
	static const char *texts[] = {"", " ", "a", "a b  c", "\ta\tb ", "'a b' c", "\"a b\"c", "a\\ b", "a\\", "'a", "\"a", "a'b\"c'd\"e'f\"",
		"$V", "${V}", "\"$V\"", "$UNSET", "\"$UNSET\"", "${UNSET:-x y}", "${UNSET-(a)}", "~", "~/x", "*.t", "*.none", "[ab].t", "?.t", "$((1+2))", "$((1+(2*3)))",
		"$(echo hi there)", "`echo hi`", "\"$(echo a b)\"", "'$(echo x)'", "$(exit 3)", "$(echo", "a|b", "a&b", "a;b", "a<b", "a>b", "a(b", "a)b", "{a,b}", "a}b", "a{b",
		"'a|b'", "\"a|b\"", "a\\|b", "a\nb", "'a\nb'", "a#b", "#a", "a #b", "-n", "-e", "--", "\\'", "\"\\\"\"", "\"`echo q`\"", "$'x'", "a=b", "!", "\\\\", "\"\\$V\"", "$((", "$()", "$((1", 0};
	setenv("V", "one two", 1);
	unsetenv("UNSET");
	setenv("HOME", "/home/test", 1);
	setenv("PATH", "/usr/bin:/bin", 1);
	char dir[] = "/tmp/gapXXXXXX";
	if (!mkdtemp(dir) || chdir(dir)) return 9;
	put("a.t", ""); put("b.t", ""); put("c d.t", "");
	for (int i = 0; texts[i]; i++)
		for (int f = 0; f < 4; f++) {
			static const int flags[] = {0, WRDE_NOCMD, WRDE_UNDEF, WRDE_NOCMD | WRDE_UNDEF | WRDE_SHOWERR};
			wordexp_t w = {0};
			if (flags[f] & WRDE_SHOWERR) { int n = open("/dev/null", O_WRONLY); dup2(n, 2); close(n); }
			show(texts[i], flags[f], &w);
			wordfree(&w);
			printf("free %zu %d\n", w.we_wordc, !w.we_wordv);
		}
	/* Files that the shell created: some redirections pass musl's check. */
	fflush(stdout);
	system("for f in *; do echo \"file $f: $(cat \"$f\")\"; done");
	wordexp_t w = {.we_offs = 3};
	show("a b", WRDE_DOOFFS, &w);
	show("c", WRDE_DOOFFS | WRDE_APPEND, &w);
	show("$V", WRDE_DOOFFS | WRDE_APPEND, &w);
	show("x|y", WRDE_DOOFFS | WRDE_APPEND, &w);
	show("z", WRDE_DOOFFS | WRDE_REUSE, &w);
	wordfree(&w);
	w.we_offs = 0;
	show("a b", 0, &w);
	show("c d", WRDE_REUSE, &w);
	show("$(echo no)", WRDE_REUSE | WRDE_NOCMD, &w);
	wordexp_t h = {.we_offs = SIZE_MAX / 4};
	R("huge offs", wordexp("a", &h, WRDE_DOOFFS));
	/* More than the initial vector. */
	char *big = malloc(40000);
	size_t n = 0;
	for (int i = 0; i < 3000; i++) n += sprintf(big + n, "w%d ", i);
	wordexp_t b = {0};
	R("big", wordexp(big, &b, 0));
	printf("count %zu last %s end %d\n", b.we_wordc, b.we_wordv[2999], !b.we_wordv[3000]);
	wordfree(&b);
	/* Signals, descriptors and children are left as they were. */
	signal(SIGCHLD, sigchld);
	sigset_t set;
	sigprocmask(0, 0, &set);
	printf("mask %d\n", sigismember(&set, SIGCHLD));
	int fd = dup(0);
	printf("fd %d\n", fd);
	close(fd);
	R("no child", waitpid(-1, 0, WNOHANG));
	/* No descriptors available. */
	wordexp_t q = {0};
	while (dup(1) >= 0) ;
	R("no fds", wordexp("a", &q, 0));
	fflush(stdout);
	unlink("b"); unlink("a.t"); unlink("b.t"); unlink("c d.t"); chdir("/"); rmdir(dir);
}

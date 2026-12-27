/* flags (2 bytes), offset, pattern, in a small tree of files */
#define _GNU_SOURCE
#include <fcntl.h>
#include <glob.h>
#include <locale.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"*", "?", "[a-c]", "[!a]", "/", "a", "b", "dir", "dir/", "*/", "*/*", ".", ".*", ".hidden", "\\", "\\*", "\\/", "star\\*", "link", "gone", "closed/*", "~", "~/", "//", "sp ace", "[", "]", "\xc3\xa9", "\xff", 0};
const size_t fuzz_max = 80;
static const char *const files[] = {"a", "b", "ab", "abc", ".hidden", "star*", "sp ace", "[x]", "\xc3\xa9", "\xff", "back\\slash", "dir/a", "dir/b", "dir/.c", "dir/sub/deep", "closed/no", "home/mine"};
void fuzz_setup(void)
{
	/* Both workers make the same tree, or find it. */
	mkdir("tree", 0755);
	if (chdir("tree")) abort();
	mkdir("dir", 0755), mkdir("dir/sub", 0755), mkdir("empty", 0755), mkdir("home", 0755), mkdir("closed", 0700);
	for (unsigned i = 0; i < sizeof files / sizeof *files; i++) { int f = open(files[i], O_CREAT | O_WRONLY, 0644); if (f >= 0) close(f); }
	if (symlink("dir", "link") || symlink("nowhere", "gone")) {}
	chmod("closed", 0);
	setenv("HOME", "home", 1);
	setlocale(LC_ALL, "C.UTF-8");
}
static int calls;
static int error(const char *path, int number) { put_text("error path", path), put_int("error number", number); return calls++ & 1; }
void fuzz_one(void)
{
	int flags = byte(), more = byte(), offset = byte() % 4;
	char *p = text(rest(), left());
	flags = (flags & (GLOB_ERR | GLOB_MARK | GLOB_NOSORT | GLOB_DOOFFS | GLOB_NOCHECK | GLOB_NOESCAPE | GLOB_PERIOD)) | (more & 1 ? GLOB_TILDE : 0) | (more & 2 ? GLOB_TILDE_CHECK : 0);
	/* The machine outside of the tree is not the same everywhere. */
	size_t first = strspn(p, "\\");
	int outside = p[first] == '/' || (p[0] == '~' && p[1] && p[1] != '/');
	for (const char *s = p; *s; s++) outside |= *s == '.' && (s[1] == '.' || s[1] == '\\' || s[1] == '*' || s[1] == '?' || s[1] == '[');
	int stars = 0;
	for (const char *s = p; *s; s++) stars += *s == '*' || *s == '?' || *s == '[';
	if (undefined("glob-outside", outside) || undefined("glob-size", stars > 12)) return;
	glob_t g;
	memset(&g, 0, sizeof g);
	g.gl_offs = offset;
	calls = more >> 2 & 1;
	int r = CALL("glob", int, glob(p, flags, more & 8 ? error : 0, &g));
	if (more & 16 && !r) r = CALL("append", int, glob(p, flags | GLOB_APPEND, 0, &g));
	put_int("count", g.gl_pathc);
	if (!r || r == GLOB_ABORTED || r == GLOB_NOSPACE) if (g.gl_pathv) {
		size_t from = flags & GLOB_DOOFFS ? offset : 0;
		for (size_t i = 0; i <= from + g.gl_pathc; i++) put_text("path", g.gl_pathv[i]);
	}
	globfree(&g);
}

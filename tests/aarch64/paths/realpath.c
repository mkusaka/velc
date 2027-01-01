#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
/* realpath in a tree of directories, files and random links; the generator is
   fixed. Usage: realpath EMPTY-DIRECTORY CALLS */
static unsigned long state = 88172645463325252ul;
static unsigned next(unsigned n) { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return (state >> 11) % n; }
static const char *const parts[] = { "a", "b", "c", "l0", "l1", "l2", "l3", "l4", "l5", "l6", "l7", "f", ".", "..", "", "nosuch", "noaccess" };
static char root[PATH_MAX];
static void path(char *p, size_t n, unsigned depth)
{
	*p = 0;
	switch (next(6)) {
	case 0: snprintf(p, n, "%s/", root); break;
	case 1: snprintf(p, n, "/"); break;
	case 2: snprintf(p, n, "%s//", next(2) ? root : ""); break;
	}
	for (unsigned k = 1 + next(depth); k; k--) {
		size_t l = strlen(p);
		snprintf(p + l, n - l, "%s%s", parts[next(sizeof parts / sizeof *parts)], k > 1 || !next(4) ? "/" : "");
	}
}
int main(int argc, char **argv)
{
	char p[3 * PATH_MAX], out[PATH_MAX], name[64];
	if (argc != 3 || chdir(argv[1]) || !getcwd(root, sizeof root)) return 1;
	size_t skip = strlen(root);
	static const char *const dirs[] = { ".", "a", "b", "a/a", "a/b", "b/c", "a/a/c" };
	for (unsigned i = 1; i < 7; i++) mkdir(dirs[i], 0755);
	mkdir("noaccess", 0);
	for (unsigned i = 0; i < 7; i++) {
		snprintf(name, sizeof name, "%s/f", dirs[i]);
		close(open(name, O_CREAT | O_WRONLY, 0644));
		for (unsigned k = 0; k < 8; k++) {
			path(p, sizeof p, 5);
			snprintf(name, sizeof name, "%s/l%u", dirs[i], k);
			if (*p) (void)!symlink(p, name);
		}
	}
	/* Cross the short result boundary both in the walk and on adding cwd. */
	for (size_t n = 126; n <= 129; n++) {
		memcpy(p, "a/", 2);
		memset(p + 2, 'x', n - 2);
		p[n] = 0;
		if (mkdir(p, 0755) || !realpath(p, out) || strncmp(out, root, skip)
		    || out[skip] != '/' || strcmp(out + skip + 1, p)) return 3;
		if (symlink(p, "long-link")) return 4;
		char *r = realpath("long-link/..", 0);
		if (!r || strncmp(r, root, skip) || strcmp(r + skip, "/a")) return 5;
		free(r);
		if (unlink("long-link") || rmdir(p)) return 6;
	}
	/* getcwd overwrites the completed walk, including when cwd promotes the result. */
	memset(name, 'n', sizeof name - 1);
	name[sizeof name - 1] = 0;
	snprintf(p, sizeof p, "%s/%s", name, name);
	if (mkdir(name, 0755) || mkdir(p, 0755) || chdir(p)) return 7;
	if (!getcwd(p, sizeof p) || !realpath(".", out) || strcmp(out, p)) return 8;
	if (!realpath("../../a/f", out) || strncmp(out, root, skip) || strcmp(out + skip, "/a/f")) return 9;
	if (chdir(root)) return 10;
	unsigned good = 0;
	for (unsigned long i = 0; i < strtoul(argv[2], 0, 10); i++) {
		if (chdir(root) || chdir(dirs[next(7)])) return 2;
		path(p, sizeof p, 9);
		if (!next(50)) {
			size_t l = strlen(p), k = PATH_MAX - 40 + next(60);
			while (l < k) { p[l] = "./"[l % 2]; l++; }
			p[l] = 0;
		}
		memset(out, 'x', sizeof out);
		errno = 0;
		char *r = realpath(p, next(2) ? out : 0);
		int e = errno;
		if (r) good++;
		/* The two runs may have different roots. */
		const char *shown = !r ? "-" : strncmp(r, root, skip) ? r : r + skip;
		printf("%lu %s %d %.90s\n", i, shown, r ? 0 : e, strncmp(p, root, skip) ? p : p + skip);
		if (r && r != out) free(r);
	}
	return good == 0;
}

/* getopt, getopt_long and getopt_long_only on every vector of up to three words
   from a small set, and on single cases that the sweep does not contain. */
#include "gaps.h"
#include <getopt.h>
#include <locale.h>
#include <sys/mman.h>
extern int __optpos, optreset;

static uint64_t hash;
static void mix(const void *p, size_t n) { for (const unsigned char *b = p; n--; b++) hash = (hash ^ *b) * 0x100000001b3; }
static int diag, flagged;
static char *name = "prog";

/* Walk a vector to its end. Each step gives everything that a program sees. */
static void walk(int mode, const char *spec, const struct option *longs, char **words, int n, int argc, int show)
{
	char *v[8] = {name}; int idx, r, steps = 0;
	for (int i = 0; i < n; i++) v[i + 1] = words[i];
	optind = 0; optarg = 0; optopt = 0; flagged = 0; ftruncate(diag, 0); lseek(diag, 0, 0);
	do {
		idx = -7; errno = 0;
		r = mode == 0 ? getopt(argc, v, spec) : mode == 1 ? getopt_long(argc, v, spec, longs, &idx) : getopt_long_only(argc, v, spec, longs, &idx);
		/* Which word the argument points into, and where. */
		int in = -1, at = 0, order = 0;
		for (int i = 0; i < n; i++) if (optarg >= words[i] && optarg <= words[i] + strlen(words[i])) { in = i; at = optarg - words[i]; break; }
		for (int i = 0; i < n + 1; i++) for (int k = 0; k < n; k++) if (v[i] == words[k]) { order = order * 4 + k; break; }
		int state[] = {r, optind, optopt, idx, in, at, order, !optarg, flagged, r == -1 ? 0 : errno, __optpos};
		mix(state, sizeof state);
		if (show) { for (int i = 0; i < 11; i++) printf(" %d", state[i]); puts(""); }
	} while (r != -1 && ++steps < 12);
	char text[600]; int k = pread(diag, text, 599, 0); text[k < 0 ? 0 : k] = 0; mix(text, k);
	if (show && k > 0) printf(" said %s", text);
}
static struct option longs[] = {{"foo", 0, 0, 'F'}, {"food", 1, 0, 'D'}, {"bar", 2, 0, 'B'}, {"b", 1, &flagged, 9}, {"set", 0, &flagged, 5}, {"a", 0, 0, 'A'}, {0}};
static struct option one[] = {{"foo", 2, 0, 'F'}, {0}};
static struct option raw[] = {{"\377oo", 0, 0, 'R'}, {"\303\251t", 0, 0, 'E'}, {0}};

static void sweep(const char *locale, char **words, int count, const char *const *specs, const struct option *const *sets)
{
	for (; *specs; specs++) for (int mode = 0; mode < 3; mode++) for (int s = 0; sets[s] && (mode || !s); s++) for (opterr = 0; opterr < 2; opterr++) {
		hash = 0xcbf29ce484222325;
		char *v[3];
		for (int n = 0; n < 4; n++) {
			int all = 1; for (int i = 0; i < n; i++) all *= count;
			/* Messages cost a system call each: fewer vectors there. */
			for (int k = 0; k < all; k += opterr && n == 3 ? 7 : 1) { int x = k; for (int i = 0; i < n; i++, x /= count) v[i] = words[x % count]; walk(mode, *specs, sets[s], v, n, n + 1, 0); }
		}
		printf("%s \"%s\" mode %d set %d messages %d %016llx\n", locale, *specs, mode, s, opterr, (unsigned long long)hash);
	}
}
#define CASE(mode, spec, set, argc, ...) do { char *w[] = {__VA_ARGS__}; printf("case %d \"%s\" %d %s\n", mode, spec, argc, #__VA_ARGS__); walk(mode, spec, set, w, sizeof w / sizeof *w, argc, 1); } while (0)

int main(void)
{
	/* The address of the word gives its number, so no two may be one string. */
	static char words[][8] = {"-a", "-b", "-ab", "-bx", "-", "--", "x", "--foo", "--fo", "--foo=1", "--food", "--b", "--ba=", "--set", "-foo", "-:", "--zz", "--=", "", "-a=b"};
	static char bytes[][8] = {"-\377", "-a\377", "-\303\251", "-\303", "--\377oo", "-\377oo", "-\303\251t", "x", "-\303\251x"};
	char *w[20], *b[9];
	for (int i = 0; i < 20; i++) w[i] = words[i];
	for (int i = 0; i < 9; i++) b[i] = bytes[i];
	static const char *const specs[] = {"", "ab", "a:b", "ab:", "ab::", ":ab:", "+ab:", "-ab:", "-:a:b::", "+:b:", "a-:b", 0};
	static const struct option *const sets[] = {longs, one, 0};
	diag = memfd_create("messages", 0); int out = dup(1); (void)out; dup2(diag, 2);
	sweep("C", w, 20, specs, sets);
	static const char *const wide[] = {"\377", "a\377", "\303\251:", "\303\251x", "a:\303", ":\303\251\377:", 0};
	static const struct option *const rawset[] = {raw, 0};
	sweep("C", b, 9, wide, rawset);
	printf("locale %d\n", !!setlocale(LC_CTYPE, "C.UTF-8"));
	sweep("UTF-8", b, 9, wide, rawset);
	opterr = 1;
	puts("## an invalid byte in the option and in the specification");
	CASE(0, "a\377", 0, 2, "-\377");
	CASE(2, "a\377", raw, 2, "-\377");
	puts("## argc is not the end of the vector");
	CASE(0, "a:", 0, 2, "-a", "next");
	CASE(0, "a:", 0, 5, "-a");
	CASE(0, ":a:", 0, 2, "-a", "next");
	CASE(1, "a:", longs, 2, "-a", "next");
	CASE(1, "a", longs, 2, "--food", "next");
	puts("## an empty long name and a dash in the specification");
	CASE(2, "-a", one, 2, "--=x");
	CASE(2, "a", one, 2, "--=x");
	CASE(1, "-a", one, 2, "--=x");
	name = "";
	CASE(0, "a", 0, 2, "-z");
}

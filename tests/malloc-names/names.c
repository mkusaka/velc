/* A program that has some functions of the malloc family itself. run.py compiles this file once with
 * MAIN and once for each function, and links the program with every choice of them. */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <glob.h>
#include <locale.h>
#include <malloc.h>
#include <pthread.h>
#include <regex.h>
#include <search.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include <wchar.h>

enum { MALLOC, CALLOC, REALLOC, FREE, MEMALIGN, ALIGNED_ALLOC, POSIX_MEMALIGN, MALLOC_USABLE_SIZE, NAMES };
extern int calls[NAMES], foreign;
void *take(int name, size_t align, size_t n);
int mine(const void *p);

#ifdef MAIN
#define X(name) extern char own_##name[] __attribute__((weak));
X(malloc) X(calloc) X(realloc) X(free) X(memalign) X(aligned_alloc) X(posix_memalign) X(malloc_usable_size)
#define OWN(name) (own_##name != 0)
int calls[NAMES], foreign;
static char pool[64 << 20] __attribute__((aligned(4096)));
static size_t used = 16;
void *take(int name, size_t align, size_t n)
{
	calls[name]++;
	if (align < 16) align = 16;
	used = (used + 16 + align - 1) & -align;
	void *p = pool + used;
	memcpy(pool + used - 8, &n, 8);
	used += n;
	memset(p, 0xa5, n);
	return p;
}
int mine(const void *p) { return (uintptr_t)p >= (uintptr_t)pool && (uintptr_t)p < (uintptr_t)pool + sizeof pool; }

static char line[1000];
static int at;
#define say(...) (at += snprintf(line + at, sizeof line - at, __VA_ARGS__))
static const char *from(const void *p) { return !p ? "null" : mine(p) ? "own" : "libc"; }
/* What the library must not do with a block of the program: the C standard does not allow it either. */
static int blocks(void) { return OWN(malloc) || OWN(calloc) || OWN(realloc); }
static int aligned(void) { return OWN(malloc) || OWN(aligned_alloc) || OWN(memalign) || OWN(posix_memalign); }
#define FREES (OWN(free) || !blocks())
/* The realloc of the program asks malloc_usable_size how much a block of the library has. */
#define GROWS (OWN(realloc) ? !OWN(malloc_usable_size) || (OWN(malloc) && OWN(calloc)) : !(OWN(malloc) || OWN(calloc)))
static void *idle(void *p) { return p; }

static int step(int n)
{
	void *p = 0;
	char *s = 0;
	size_t room = 0;
	at = 0;
	errno = 0;
	switch (n) {
	case 0: p = malloc(10); say("malloc %s", from(p)); break;
	case 1: {
		volatile char *z = p = calloc(3, 5);
		int bad = 0;
		for (int i = 0; p && i < 15; i++) bad |= z[i];
		say("calloc %s %d", from(p), bad);
		break;
	}
	case 2: p = realloc(0, 10); say("realloc %s", from(p)); break;
	case 3: p = memalign(64, 100); say("memalign %s %d %d", from(p), errno, (int)((uintptr_t)p % 64)); break;
	case 4: p = aligned_alloc(64, 128); say("aligned_alloc %s %d %d", from(p), errno, (int)((uintptr_t)p % 64)); break;
	case 5: { int r = posix_memalign(&p, 64, 100); say("posix_memalign %d %s", r, from(p)); break; }
	case 6: p = reallocarray(0, 3, 5); say("reallocarray %s", from(p)); break;
	case 7: p = valloc(100); say("valloc %s %d %d", from(p), errno, (int)((uintptr_t)p % 4096)); break; /* by memalign */
	case 8:
		if (OWN(malloc) != OWN(malloc_usable_size)) return 1;
		say("usable %d", malloc_usable_size(malloc(24)) >= 24);
		break;
	case 9:
		if (!GROWS) return 1;
		s = malloc(10); strcpy(s, "content"); s = realloc(s, 5000);
		say("grown %s %.7s", from(s), s);
		break;
	case 10: if (!FREES) return 1; free(malloc(10)); say("freed"); break;
	case 11: if (!OWN(free) && aligned()) return 1; free(aligned_alloc(64, 64)); say("aligned freed"); break;
	case 12: s = strdup("x"); say("strdup %s", from(s)); break;
	case 13: if (!GROWS) return 1; at = 0; { int r = asprintf(&s, "%d", 57); say("asprintf %d %s", r, from(s)); } break;
	case 14: {
		FILE *f = fopen("/proc/self/status", "r");
		int own = mine(f);
		if (!GROWS) return 1;
		say("getline %d %s file %d", getline(&s, &room, f) > 0, from(s), own);
		if (FREES) say(" close %d", fclose(f));
		break;
	}
	case 15: {
		if (!GROWS || !FREES) return 1;
		FILE *f = open_memstream(&s, &room);
		for (int i = 0; i < 3000; i++) fputc('a', f);
		say("memstream %d %s %d", fclose(f), from(s), (int)room);
		break;
	}
	case 16: { DIR *d = opendir("/"); say("opendir %s", from(d)); if (FREES) say(" %d", closedir(d)); break; }
	case 17: {
		regex_t r;
		if (!GROWS || !FREES) return 1;
		say("regcomp %d", regcomp(&r, "(a|b)*c+", REG_EXTENDED));
		say(" %d", regexec(&r, "xabcc", 0, 0, 0));
		regfree(&r);
		break;
	}
	case 18: if (!GROWS) return 1; say("setenv %d", setenv("NEW", "1", 1)); break;
	case 19: say("hcreate %d", hcreate(20)); if (FREES) hdestroy(); break;
	case 20: {
		glob_t g;
		if (!GROWS || !FREES) return 1;
		say("glob %d", glob("/pro*", 0, 0, &g));
		globfree(&g);
		break;
	}
	case 21: s = realpath("/", 0); say("realpath %s", from(s)); break;
	case 22: s = getcwd(0, 0); say("getcwd %s", from(s)); break;
	case 23: { struct dirent **l; if (!GROWS || !FREES) return 1; say("scandir %d", scandir("/proc/self/fdinfo", &l, 0, alphasort) > 2); break; }
	case 24: { pthread_t t; say("thread %d", pthread_create(&t, 0, idle, 0)); say(" %d", pthread_join(t, 0)); break; }
	case 25: { pthread_key_t k; say("atfork %d %d", pthread_atfork(0, 0, 0), pthread_key_create(&k, 0)); break; }
	case 26: say("locale %s", from(setlocale(LC_ALL, "xx.UTF-8"))); break;
	case 27: { wchar_t *w = wcsdup(L"x"); say("wcsdup %s", from(w)); break; }
	case 28: { FILE *f = fmemopen(0, 10, "w+"); say("fmemopen %s", from(f)); break; }
	case 29: { struct lconv *l = localeconv(); FILE *f = popen("exit 3", "r"); say("popen %d %s", l != 0, from(f)); if (FREES) say(" %d", pclose(f)); break; }
	case 30: say("calloc %s %d", from(calloc((size_t)-1, 2)), errno); break;
	case 31: { void *q = &room; int r = posix_memalign(&q, 3, 8); say("posix_memalign %d %d", r, q == &room); break; }
	default: return -1;
	}
	return 0;
}

int main(void)
{
	for (int n = 0;; n++) {
		int status = 0;
		pid_t child = fork();
		if (!child) {
			int r = step(n);
			if (r < 0) _exit(1);
			if (!r) {
				/* What the program calls itself is part of the comparison. Which functions of the
				 * family a function like regcomp uses for its own memory is not. */
				if (n < 12) for (int i = 0; i < NAMES; i++) say(" %d", calls[i]);
				/* With all of the family the program never gets a block of the library to free. */
				if (OWN(malloc) && OWN(calloc) && OWN(realloc)) say(" foreign %d", foreign);
				say("\n");
				write(1, line, at);
			}
			_exit(0);
		}
		waitpid(child, &status, 0);
		if (WIFSIGNALED(status)) {
			at = snprintf(line, sizeof line, "step %d dies\n", n);
			write(1, line, at);
		} else if (WEXITSTATUS(status)) return 0;
	}
}

#else
#define X2(name) char own_##name[1];
#define X(name) X2(name)
X(NAME)
#if WHICH == 0
void *malloc(size_t n) { return take(MALLOC, 16, n); }
#elif WHICH == 1
void *calloc(size_t n, size_t m) { return n && m > (size_t)-1 / n ? 0 : memset(take(CALLOC, 16, n * m), 0, n * m); }
#elif WHICH == 2
void *realloc(void *p, size_t n)
{
	size_t old = mine(p) ? 0 : malloc_usable_size(p);
	void *q = take(REALLOC, 16, n);
	if (mine(p)) memcpy(&old, (char *)p - 8, 8);
	return p ? memcpy(q, p, old < n ? old : n) : q;
}
#elif WHICH == 3
void free(void *p) { calls[FREE] += p != 0; foreign += p && !mine(p); }
#elif WHICH == 4
void *memalign(size_t a, size_t n) { return take(MEMALIGN, a, n); }
#elif WHICH == 5
void *aligned_alloc(size_t a, size_t n) { return take(ALIGNED_ALLOC, a, n); }
#elif WHICH == 6
int posix_memalign(void **out, size_t a, size_t n) { *out = take(POSIX_MEMALIGN, a, n); return 0; }
#else
size_t malloc_usable_size(void *p) { size_t n = 0; calls[MALLOC_USABLE_SIZE]++; if (mine(p)) memcpy(&n, (char *)p - 8, 8); return n; }
#endif
#endif

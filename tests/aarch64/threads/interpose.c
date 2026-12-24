/* A program that supplies malloc, free and aligned_alloc, but not calloc,
 * reallocarray, posix_memalign or memalign, which must use its versions. */
#define _GNU_SOURCE
#include <malloc.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static char pool[1 << 16]; static size_t used; static int calls;
void *malloc(size_t n) { void *p = pool + used; used += (n + 15) & -16; calls++; memset(p, 0xa5, n); return p; }
void free(void *p) { if (p && ((char *)p < pool || (char *)p >= pool + sizeof pool)) abort(); }
static int mine(void *p) { return (char *)p >= pool && (char *)p < pool + sizeof pool; }
void *aligned_alloc(size_t a, size_t n) { used = (used + a - 1) & -a; return malloc(n); }
int main(void) {
	char *volatile a = calloc(3, 5); int zero = 1; for (int i = 0; i < 15; i++) zero &= !a[i];
	int first = calls; free(a);
	void *q = 0; int m = posix_memalign(&q, 64, 64); int second = calls;
	void *volatile r = memalign(128, 8); int third = calls;
	void *volatile s = strdup("x");
	char line[200]; int n = snprintf(line, sizeof line, "calloc=%d zero=%d calls=%d posix=%d %d %d memalign=%d %d strdup=%d\n", mine(a), zero, first, m, mine(q), second, mine(r), third, mine(s));
	fwrite(line, 1, n, stdout); fflush(stdout); return 0;
}

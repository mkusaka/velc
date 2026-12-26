#define _GNU_SOURCE 1
#include <stdlib.h>
#include <wchar.h>
#include "../observe.h"

static unsigned mallocs, frees, fail_at;
static int deny;
void *__real_malloc(size_t);
void __real_free(void *);
void *__real_realloc(void *, size_t);
void *__wrap_malloc(size_t n) { if (++mallocs == fail_at) { errno = ENOMEM; return NULL; } return __real_malloc(n); }
void __wrap_free(void *p) { if (p) ++frees; __real_free(p); }
void *__wrap_realloc(void *p, size_t n) { if (deny) { errno = ENOMEM; return NULL; } return __real_realloc(p, n); }

int main(void)
{
	wchar_t sentinel = 36, *p;
	size_t z;
	FILE *f;
	/* Every allocation fails once. */
	for (unsigned i = 1; i <= 4; i++) {
		p = &sentinel; z = 44; mallocs = frees = 0; fail_at = i;
		SEE((f = open_wmemstream(&p, &z)) != 0);
		fail_at = 0;
		SEE(mallocs); SEE(frees); SEE(p == &sentinel); SEE(z);
		if (f) { SEE(fclose(f)); free(p); break; }
	}
	/* The text cannot grow. */
	p = NULL; z = 44;
	SEE((f = open_wmemstream(&p, &z)) != 0);
	SEE(p && !*p); SEE(z);
	wchar_t *first = p;
	deny = 1;
	SEE(fputwc(L'x', f)); SEE(fflush(f)); SEE(ferror(f)); SEE(z); SEE(p == first); SEE(p[0]);
	deny = 0;
	clearerr(f);
	SEE(fputwc(L'y', f)); SEE(fclose(f)); SEE(z);
	BYTES(p, (z + 1) * sizeof *p);
	free(p);
	return 0;
}

#define _GNU_SOURCE 1
#include <stdint.h>
#include <stdlib.h>
#include "../observe.h"

static unsigned deny, hits, frees;
static void *owned;
void *__real_realloc(void *, size_t);
void __real_free(void *);
void *__wrap_realloc(void *p, size_t n)
{
	hits++;
	if (deny) { errno = ENOMEM; return NULL; }
	void *q = __real_realloc(p, n);
	if (q) owned = q;
	return q;
}
void __wrap_free(void *p) { if (p && p == owned) { frees++; owned = NULL; } __real_free(p); }

int main(void)
{
	char contents[] = "a\nlong unmatched tail", back[24];
	FILE *f = fmemopen(contents, sizeof contents - 1, "r");
	size_t len = 777;
	const char *p;
	SEE(f != 0); SEE(setvbuf(f, back, _IOFBF, sizeof back));
	deny = 1;
	/* The first line is in the buffer and needs no memory. */
	SEE((p = fgetln(f, &len)) != 0); SEE(len); SEE(hits); SEE(p >= back && p < back + sizeof back);
	BYTES(p, 2);
	len = 555;
	SEE((p = fgetln(f, &len)) != 0); SEE(len); SEE(ferror(f)); SEE(feof(f)); SEE(hits != 0);
	clearerr(f);
	deny = 0;
	SEE((p = fgetln(f, &len)) != 0); SEE(len); SEE(feof(f)); SEE(p == owned);
	if (p) BYTES(p, len);
	SEE(fclose(f)); SEE(frees); SEE(owned == 0);
	return 0;
}

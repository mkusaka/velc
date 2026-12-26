#define _GNU_SOURCE
#include <stdlib.h>
#include "../observe.h"
static int armed, calls;
void *__real_realloc(void *, size_t);
void *__wrap_realloc(void *p, size_t n) { if (armed) { ++calls; errno = ENOMEM; return 0; } return __real_realloc(p, n); }

int main(void)
{
	char raw[120], *p = malloc(64), *first = p;
	size_t cap = 64;
	memset(raw, 'x', sizeof raw); raw[63] = '\n'; raw[64] = '?';
	memset(p, 'z', cap);
	FILE *f = tmpfile();
	SEE(fwrite(raw, 1, sizeof raw, f)); SEE(fflush(f)); SEE(fseek(f, 0, SEEK_SET));
	armed = 1;
	SEE(getline(&p, &cap, f)); SEE(ferror(f)); SEE(feof(f)); SEE(calls); SEE(calls == 0 || p == first); SEE(cap); SEE(ftell(f));
	BYTES(p, 64);
	armed = 0;
	clearerr(f);
	SEE(getline(&p, &cap, f)); SEE(cap); SEE(ftell(f)); SEE(fgetc(f));
	BYTES(p, 2);
	free(p);
	SEE(fclose(f));
	return 0;
}

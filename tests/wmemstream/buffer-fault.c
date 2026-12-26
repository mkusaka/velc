#define _GNU_SOURCE 1
#include <stdio_ext.h>
#include <stdlib.h>
#include <wchar.h>
#include "../observe.h"

static int deny, grown, freed;
static const char *borrowed;
void *__real_realloc(void *, size_t);
void __real_free(void *);
void *__wrap_realloc(void *p, size_t n) { grown++; if (deny) { errno = ENOMEM; return NULL; } return __real_realloc(p, n); }
void __wrap_free(void *p) { if (p && p == borrowed) { freed++; return; } __real_free(p); }

int main(void)
{
	for (int now = 0; now < 2; now++) {
		char buf[42];
		wchar_t *s = NULL;
		size_t len = 88;
		memset(buf, 0x5c, sizeof buf);
		borrowed = buf + 1;
		FILE *f = open_wmemstream(&s, &len);
		SEE(f != 0); SEE(setvbuf(f, buf + 1, _IOFBF, 40));
		wchar_t *first = s;
		deny = 1; grown = 0;
		SEE(fputwc(L'q', f)); SEE(len); SEE(s == first); SEE(s[0]); SEE(grown); SEE(__fpending(f));
		if (now) SEE(fclose(f));
		else {
			SEE(fflush(f)); SEE(ferror(f)); SEE(__fpending(f));
			deny = 0;
			clearerr(f);
			SEE(fflush(f)); SEE(__fpending(f)); SEE(fputwc(L'r', f)); SEE(fclose(f));
		}
		SEE(len); SEE(grown); SEE(freed); SEE(buf[0]); SEE(buf[41]);
		BYTES(s, (len + 1) * sizeof *s);
		deny = 0;
		free(s);
	}
	return 0;
}

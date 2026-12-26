/* setenv, putenv, unsetenv and clearenv in long random orders, also with a
   program that exchanges environ. The strings of the other vector stay valid. */
#include "gaps.h"
extern char **environ;

static char *worlds[2][64];
static unsigned seed = 1;
static unsigned pick(unsigned n) { seed = seed * 1103515245 + 12345; return (seed >> 16) % n; }
static void show(void)
{
	if (!environ) { puts("  no vector"); return; }
	for (char **e = environ; *e; e++) printf(" [%s]", *e);
	puts("");
}
/* Freed memory comes back here and gets other bytes. */
static void churn(void) { char *p[8]; for (int i = 0; i < 8; i++) { p[i] = malloc(3 + i * 5); memset(p[i], '#', 3 + i * 5); } for (int i = 0; i < 8; i++) free(p[i]); }
static void exchange(int from)
{
	int n = 0; if (environ) for (; environ[n]; n++) worlds[from][n] = environ[n];
	worlds[from][n] = 0; environ = worlds[!from];
}
int main(void)
{
	static const char *const names[] = {"A", "B", "AB", "ABC", "", "A=", "=", "B=1", "A\xff"};
	static const char *const values[] = {"", "1", "=", "a longer value", "x=y"};
	static char own[][24] = {"A=own", "AB=own", "ABC=", "B", "A", "", "=", "=x", "A\xff=1", "B=own=2"};
	static char *none[] = {0}; environ = none;

	setenv("A", "first", 1); char *a = getenv("A"); static char *next[2]; environ = next;
	setenv("B", "second", 1); churn(); printf("kept %s\n", a); show();
	R("clearenv", clearenv()); churn(); printf("kept %s\n", a); show(); R("clearenv", clearenv()); R("unsetenv", unsetenv("A"));

	int world = 0;
	for (int i = 0; i < 6000; i++) {
		if (i % 500 == 0) { R("clear", clearenv()); show(); }
		const char *n = names[pick(9)], *v = values[pick(5)];
		switch (pick(12)) {
		case 0: case 1: case 2: case 3: printf("set %s %s", n, v); R("", setenv(n, v, pick(2))); break;
		case 4: case 5: { char *s = own[pick(10)]; int used = 0; for (int w = 0; w < 64 && worlds[!world][w]; w++) used |= worlds[!world][w] == s; if (used) break; printf("put %s", s); R("", putenv(s)); break; }
		case 6: case 7: case 8: printf("unset %s", n); R("", unsetenv(n)); break;
		case 9: S("get", getenv(n)); break;
		case 10: { char *old = getenv("A"); if (old && !strchr(old, '#')) { printf("from itself"); R("", setenv("A", old + (*old != 0), 1)); } break; }
		default: if (pick(4) == 0) { exchange(world); world = !world; puts("exchange"); }
		}
		churn(); show();
	}
	return 0;
}

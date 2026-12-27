/* What swprintf stores of an integer that makes the length too large. */
#include <errno.h>
#include <stdio.h>
#include <wchar.h>

#define W(...) do { \
	wchar_t b[24]; \
	for (int i = 0; i < 24; i++) b[i] = '~'; \
	errno = 0; \
	int r = swprintf(b, 20, __VA_ARGS__), e = errno; \
	printf("%d %d [", r, e); \
	for (int i = 0; i < 24; i++) printf("%lc", b[i] ? b[i] : L'_'); \
	puts("]"); \
} while (0)

int main(void)
{
	W(L"ab%2147483646d|", 333);
	W(L"ab%-2147483646d|", 333);
	W(L"ab%02147483646d|", -333);
	W(L"ab%.2147483646d|", 333);
	W(L"ab%#.2147483645x|", 333);
	W(L"ab%2147483647lu|", 7L);
	W(L"ab%1$-2147483647o|", 8);
	W(L"ab%2147483645d|", 333);
	W(L"ab%2147483647d%d", 1, 2);
	return 0;
}

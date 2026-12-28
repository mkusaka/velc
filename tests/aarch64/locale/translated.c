/* The text of the library in a program that names nothing of a locale except newlocale: with a
 * static library, newlocale itself has to bring the part that translates. */
#define _GNU_SOURCE
#include <locale.h>
#include <string.h>
#include <unistd.h>

int main(void)
{
	locale_t l = newlocale(LC_ALL_MASK, "", 0);
	if (!l) return 2;
	for (int i = 0; i < 40; i++) {
		const char *text = strerror_l(i, l);
		if (write(1, text, strlen(text)) < 0 || write(1, "\n", 1) < 0) return 1;
	}
	return 0;
}

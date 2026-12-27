/* The second word of a thread points to its TLS vector: a count, then the
   image of each module. A conversion in progress is not stored there. */
#include <locale.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <wchar.h>

__thread int mine = 7;
static void show(const char *when)
{
#ifdef __x86_64__
	uintptr_t *vector = ((uintptr_t **)pthread_self())[1];
	char *image = (char *)vector[1];
	int found = 0;
	for (int i = 0; i < 64; i += 4) found |= image + i == (char *)&mine;
	printf("%s: %d modules, image %d\n", when, (int)vector[0], found);
#endif
	printf("%s: %d\n", when, mine);
}
int main(void)
{
	wchar_t w;
	if (!setlocale(LC_CTYPE, "C.UTF-8")) return 1;
	show("before");
	printf("%d\n", (int)mbrtowc(&w, "\xe3", 1, 0));
	printf("%d\n", (int)mbrlen("\xe3", 1, 0));
	show("within a character");
	return 0;
}

/* Every function with a hidden conversion state has one state, which all
   threads share: C11 7.28.1p1 and 7.29.6.3p1. */
#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <pthread.h>
#include <stdio.h>
#include <uchar.h>
#include <wchar.h>

static int part;
static void say(const char *name, size_t r)
{
	printf("%s %d: %zd %d\n", name, part, (ssize_t)r, r == (size_t)-1 ? errno : 0);
	errno = 0;
}
static void *step(void *unused)
{
	const char *bytes = part ? "\x81\x82" : "\xe3";
	size_t n = part ? 2 : 1;
	wchar_t w = 0;
	char16_t c16 = 0;
	char32_t c32 = 0;
	char out[8] = "";
	say("mbrtowc", mbrtowc(&w, bytes, n, 0));
	say("mbrlen", mbrlen(bytes, n, 0));
	say("mbrtoc16", mbrtoc16(&c16, bytes, n, 0));
	say("mbrtoc32", mbrtoc32(&c32, bytes, n, 0));
	say("c16rtomb", c16rtomb(out, part ? 0xde00 : 0xd83d, 0));
	const char *p = bytes;
	wchar_t many[4] = {0};
	say("mbsnrtowcs", mbsnrtowcs(many, &p, n, 4, 0));
	printf("%lx %x %lx %lx %s\n", (long)w, c16, (long)c32, (long)many[0], out);
	return unused;
}
int main(void)
{
	if (!setlocale(LC_CTYPE, "C.UTF-8")) return 1;
	/* Each round starts in one thread and ends in another. */
	for (int round = 0; round < 2; round++)
		for (part = 0; part < 2; part++) {
			pthread_t t;
			if (round == part) step(0);
			else if (pthread_create(&t, 0, step, 0) || pthread_join(t, 0)) return 2;
		}
	return 0;
}

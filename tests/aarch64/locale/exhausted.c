/* A locale file when there is no memory for its record: it may not stay mapped. The library's
 * own allocator fails. The public malloc of velc remains available. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int none, denied, control;
static int fail(void)
{
	if (!none || control) return 0;
	denied++;
	errno = ENOMEM;
	return 1;
}
extern __attribute__((weak)) void *__real___libc_malloc(size_t);
void *__wrap___libc_malloc(size_t n)
{
	return fail() ? NULL : __real___libc_malloc(n);
}
void *locale_allocate(size_t n)
{
	return fail() ? NULL : malloc(n);
}

/* How often a locale file is mapped. */
static int mapped(const char *name)
{
	static char text[1 << 16];
	size_t n = 0;
	ssize_t r;
	int fd = open("/proc/self/maps", O_RDONLY), count = 0;
	while ((r = read(fd, text + n, sizeof text - 1 - n)) > 0) n += r;
	close(fd);
	text[n] = 0;
	for (char *p = text; (p = strstr(p, name)); p++) count++;
	return count;
}
static void row(int category, const char *name)
{
	const char *r = setlocale(category, name);
	printf("%s %d [%s] -> %s", none ? "none" : "some", category, name, r ? r : "(null)");
	r = setlocale(category, 0);
	printf(" now %s", r ? r : "(null)");
	printf(" files %d %d\n", mapped("/first/de_DE"), mapped("/second/two"));
}
int main(int argc, char **argv)
{
	(void)argv;
	control = argc > 2;
	static const char *names[] = {"de_DE", "two", "xx", ""};
	for (int turn = 0; turn < 3; turn++) {
		none = turn != 1;
		for (int c = 0; c < 7; c++) for (int i = 0; i < 4; i++) row(c, names[i]);
		if (!turn && !denied) return 77;
		none = 0;
		setlocale(LC_ALL, "C");
	}
	return 0;
}

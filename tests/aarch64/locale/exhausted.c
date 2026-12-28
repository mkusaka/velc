/* A locale file when there is no memory for its record: it may not stay mapped. The library's
 * own allocator fails, which --wrap reaches in musl and in velc. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static int none;
#define FAILING(name) \
	extern __attribute__((weak)) void *__real_##name(size_t); \
	void *__wrap_##name(size_t n) \
	{ \
		if (none) { errno = ENOMEM; return 0; } \
		return __real_##name(n); \
	}
FAILING(__libc_malloc)
FAILING(__velc_malloc)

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
int main(void)
{
	static const char *names[] = {"de_DE", "two", "xx", ""};
	for (int turn = 0; turn < 3; turn++) {
		none = turn != 1;
		for (int c = 0; c < 7; c++) for (int i = 0; i < 4; i++) row(c, names[i]);
		none = 0;
		setlocale(LC_ALL, "C");
	}
	return 0;
}

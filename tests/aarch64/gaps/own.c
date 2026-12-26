/* A program with a malloc of its own. Functions that allocate for themselves
   must not call it: such a malloc may use them, as jemalloc uses pthread_atfork,
   and may hold a lock then. */
#include "gaps.h"
#include <aio.h>
#include <libintl.h>
#include <locale.h>
#include <pthread.h>
#include <spawn.h>
#include <time.h>

static char pool[1 << 20];
static size_t used;
static int calls, inside, nested;
static void nothing(void) {}
static void enter(void)
{
	calls++;
	if (inside) nested++;
	inside++;
	if (calls == 1) pthread_atfork(nothing, nothing, nothing);
	inside--;
}
void *malloc(size_t n)
{
	enter();
	size_t *p = (void *)(pool + used);
	used += (n + 31) & -16;
	if (used > sizeof pool) _exit(9);
	*p = n;
	return p + 2;
}
void free(void *p)
{
	if (p) enter();
	if (p && ((char *)p < pool || (char *)p >= pool + sizeof pool)) _exit(8);
}
void *calloc(size_t n, size_t m) { return memset(malloc(n * m), 0, n * m); }
void *realloc(void *p, size_t n)
{
	void *q = malloc(n);
	size_t old = p ? ((size_t *)p)[-2] : 0;
	return p ? memcpy(q, p, old < n ? old : n) : q;
}
#define COUNT(e) do { int c_ = calls; e; int d_ = calls - c_; printf("%s: %d\n", #e, d_); } while (0)

int main(void)
{
	static char text[4096];
	setvbuf(stdout, text, _IOFBF, sizeof text);
	free(malloc(10));
	printf("nested %d\n", nested);
	for (int i = 0; i < 3; i++) COUNT(pthread_atfork(nothing, 0, 0));
	for (int i = 0; i < 40; i++) atexit(nothing);
	COUNT(atexit(nothing));
	locale_t l, m;
	COUNT(l = newlocale(LC_ALL_MASK, "C.UTF-8", 0));
	COUNT(l = newlocale(LC_TIME_MASK, "xx_XX", 0));
	COUNT(m = duplocale(l));
	COUNT(freelocale(m));
	COUNT(freelocale(l));
	COUNT(setlocale(LC_ALL, "yy_YY.UTF-8"));
	posix_spawn_file_actions_t f;
	posix_spawn_file_actions_init(&f);
	COUNT(posix_spawn_file_actions_addopen(&f, 5, "/dev/null", 0, 0));
	COUNT(posix_spawn_file_actions_adddup2(&f, 5, 6));
	COUNT(posix_spawn_file_actions_addclose(&f, 5));
	COUNT(posix_spawn_file_actions_addchdir_np(&f, "/"));
	COUNT(posix_spawn_file_actions_addfchdir_np(&f, 7));
	COUNT(posix_spawn_file_actions_destroy(&f));
	COUNT(textdomain("some"));
	COUNT(bindtextdomain("some", "/nonexistent"));
	COUNT(gettext("word"));
	COUNT(gettext("word"));
	COUNT(tzset());
	char c;
	struct aiocb a = {.aio_fildes = open("/dev/zero", O_RDONLY), .aio_buf = &c, .aio_nbytes = 1};
	const struct aiocb *list[] = {&a};
	COUNT(aio_read(&a); aio_suspend(list, 1, 0));
	COUNT(free(strdup("text")));
	pid_t pid;
	COUNT(pid = fork(); if (!pid) _exit(0); waitpid(pid, 0, 0));
	return 0;
}

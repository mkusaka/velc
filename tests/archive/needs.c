/* One small program for each case of needs.py. Each uses what an optional function of the library
 * serves, and as little else as it can, since any other function might load the optional one too. */
#define _GNU_SOURCE
#include <aio.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <getopt.h>
#include <libintl.h>
#include <locale.h>
#include <mntent.h>
#include <netdb.h>
#include <pthread.h>
#include <regex.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <syslog.h>
#include <threads.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

static void say(const char *s) { write(1, s, strlen(s)); write(1, "\n", 1); }

#if defined SET /* text in the language of a locale file */
static struct tm day = { .tm_mday = 6, .tm_mon = 4, .tm_year = 99, .tm_wday = 4, .tm_hour = 15 };
int main(int argc, char **argv)
{
#if SET == 0
	locale_t l = newlocale(LC_ALL_MASK, "de_DE", 0);
#elif SET == 1
	uselocale(newlocale(LC_MESSAGES_MASK | LC_TIME_MASK, "de_DE", 0));
#elif SET == 2
	setlocale(LC_ALL, "de_DE");
#elif SET == 3
	setlocale(LC_ALL, "de_DE");
	locale_t l = duplocale(LC_GLOBAL_LOCALE);
#endif
	char b[100] = "";
	wchar_t w[100];
#if READ == 0
	say(strerror_l(ENOENT, l));
#elif READ == 1
	strftime_l(b, sizeof b, "%a %B %p %x", &day, l); say(b);
#elif READ == 2
	write(1, w, sizeof *w * wcsftime_l(w, 100, L"%a %B %p %x", &day, l));
#elif READ == 3
	say(strerror(ENOENT));
#elif READ == 4
	strerror_r(ENOENT, b, sizeof b); say(b);
#elif READ == 5
	strftime(b, sizeof b, "%a %B %p %x", &day); say(b);
#elif READ == 6
	write(1, w, sizeof *w * wcsftime(w, 100, L"%a %B %p %x", &day));
#elif READ == 7
	errno = ENOENT; perror("perror");
#elif READ == 8
	say(gai_strerror(EAI_NONAME));
#elif READ == 9
	regerror(REG_NOMATCH, 0, b, sizeof b); say(b);
#elif READ == 10
	say(hstrerror(1));
#elif READ == 11
	say(strsignal(SIGSEGV));
#elif READ == 12
	char *v[] = { "prog", "-q", 0 };
	getopt(2, v, "x");
#elif READ == 13
	errno = ENOENT; dprintf(1, "%m\n");
#endif
	return 0;
}

#elif defined DIAGNOSTIC
static char missing[1024 * 1024];
struct probe { uintptr_t page; size_t size; };

static void *post(void *arg)
{
	struct probe *probe = arg;
	if (dlsym(RTLD_DEFAULT, missing)) return 0;
	const char *text = dlerror();
	if (!text || strlen(text) < sizeof missing - 1) return 0;
	// Sample the middle of the large mapping, away from the next small allocation.
	uintptr_t address = (uintptr_t)text + sizeof missing / 2;
	probe->page = address - address % probe->size;
	return 0;
}

int main(int argc, char **argv)
{
	long page = sysconf(_SC_PAGESIZE);
	if (page <= 0) return 1;
	struct probe probe = {0, (size_t)page};
	pthread_t thread;
	memset(missing, 'x', sizeof missing - 1);
	if (pthread_create(&thread, 0, post, &probe) || pthread_join(thread, 0) || !probe.page) return 2;
	// musl drains retired buffers on the next diagnostic; velc frees on exit.
	if (argc > 1 && !strcmp(argv[1], "drain")) {
		if (dlsym(RTLD_DEFAULT, "missing_diagnostic_probe_symbol") || !dlerror()) return 3;
	}
	unsigned char resident;
	return mincore((void *)probe.page, probe.size, &resident) != -1 || errno != ENOMEM;
}

#elif defined ATEXIT
extern int __cxa_atexit(void (*)(void *), void *, void *);
static void last(void) { say("last"); }
static void first(void *s) { say(s); }
__attribute__((constructor)) static void install(void)
{
	if (atexit(last) || __cxa_atexit(first, "first", 0)) _Exit(1);
}
#elif defined DOMAIN /* the domain that textdomain() chose */
int main(int argc, char **argv)
{
	setlocale(LC_ALL, "de_DE");
	bindtextdomain("app", argv[1]);
	say(gettext("hello"));
	textdomain("app");
	say(gettext("hello"));
	return 0;
}

#elif defined OPEN /* what a stream holds at the end of the program */
static ssize_t put(void *c, const char *s, size_t n) { return write(1, s, n); }
int main(int argc, char **argv)
{
#if OPEN == 0
	fputs("text", stdout);
#elif OPEN == 1
	fputs("text", fopen("/proc/self/fd/1", "a"));
#elif OPEN == 2
	fputs("text", fdopen(1, "w"));
#elif OPEN == 3
	fputs("text", freopen("/proc/self/fd/1", "a", stderr));
#elif OPEN == 4
	fputs("text", popen("cat", "w"));
#elif OPEN == 5
	cookie_io_functions_t f = { .write = put };
	fputs("text", fopencookie(0, "w", f));
#elif OPEN == 6
	struct mntent m = { "a", "b", "c", "d", 0, 0 };
	addmntent(setmntent("/proc/self/fd/1", "a"), &m);
#elif OPEN == 7
	fgetc(stdin); /* the rest goes back to the file */
#elif OPEN == 8 || OPEN == 9
	char *m = mmap(0, 100, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	if (!fork()) {
#if OPEN == 8
		fputs("text", fmemopen(m, 100, "w"));
#else
		fputs("text", tmpfile());
#endif
		return 0;
	}
	wait(0);
	say(m);
#elif OPEN == 10
	static char *p; static size_t n;
	fputs("text", open_memstream(&p, &n));
#elif OPEN == 11
	static wchar_t *p; static size_t n;
	fputws(L"text", open_wmemstream(&p, &n));
#elif OPEN == 12
	putwchar(L'x');
#elif OPEN == 13
	(putc_unlocked)('x', stdout);
#endif
	return 0;
}

#elif defined AIO /* close() ends the operations of the descriptor */
int main(int argc, char **argv)
{
	int p[2];
	static char b[8];
	pipe(p);
	static struct aiocb c;
	c.aio_fildes = p[0]; c.aio_buf = b; c.aio_nbytes = sizeof b;
	c.aio_sigevent.sigev_notify = SIGEV_NONE;
#if AIO == 0
	aio_read(&c);
#else
	struct aiocb *list[] = { &c };
	c.aio_lio_opcode = LIO_READ;
	lio_listio(LIO_NOWAIT, list, 1, 0);
#endif
	usleep(20000);
	alarm(3);
	close(p[0]);
	/* musl ends the operation before it writes the result. */
	for (int i = 0; i < 100 && aio_error(&c) == EINPROGRESS; i++) usleep(10000);
	say(aio_error(&c) == ECANCELED ? "canceled" : aio_error(&c) == EINPROGRESS ? "goes on" : "ended");
	return 0;
}

#elif defined FORK /* a lock that another thread has during fork() */
static FILE *file[2];
static void *block;
static void op(int child)
{
	static time_t t = 86400;
	struct tm tm;
#if FORK == 0
	if (child) fclose(fopen("/dev/null", "r"));
	else fflush(0); /* goes through all streams */
#elif FORK == 1
	freelocale(newlocale(LC_ALL_MASK, "xx_YY", 0));
#elif FORK == 2
	textdomain("other");
#elif FORK == 3
	bindtextdomain("app", "/nowhere");
#elif FORK == 4
	localtime_r(&t, &tm);
#elif FORK == 5
	setlogmask(255);
#elif FORK == 6
	if (!getmntent(file[child])) rewind(file[child]);
#elif FORK == 7
	struct sigaction a = { .sa_handler = SIG_DFL };
	sigaction(SIGABRT, &a, 0);
#elif FORK == 8
	setlocale(LC_ALL, "xx_YY");
#elif FORK == 9
	system(child ? "" : "sleep 0.01");
#elif FORK == 10
	/* The child needs the lock of this very class. malloc would take another one. */
	free(child ? block : malloc(16));
#endif
}
/* Whether the child ends in two seconds. It may block all signals while it waits, so no alarm() there. */
static int ends(pid_t p)
{
	int s;
	for (int i = 0; i < 20000; i++) {
		pid_t r = waitpid(p, &s, WNOHANG);
		if (r) return r == p && !s;
		usleep(100);
	}
	kill(p, SIGKILL);
	waitpid(p, &s, 0);
	return 0;
}
static void *again(void *p) { for (;;) op(0); }
int main(int argc, char **argv)
{
	pthread_t t;
#if FORK == 6
	for (int i = 0; i < 2; i++) file[i] = setmntent(argv[2], "r");
#endif
#if FORK == 0
	for (int i = 0; i < 200; i++) fopen("/dev/null", "r");
#endif
#if FORK == 10
	block = malloc(16);
#endif
	pthread_create(&t, 0, again, 0);
	usleep(1000);
	for (int i = 0; i < (FORK == 9 ? 50 : 1500); i++) {
		pid_t p = fork();
		if (!p) { op(1); _exit(0); }
		if (p < 0) { say("no child"); _exit(1); }
		if (!ends(p)) { say("a child waits for ever"); _exit(1); }
	}
	say("each child goes on");
	_exit(0);
}

#elif defined HELD /* a stream that an ended thread had, for a later thread with the same number */
static FILE *f;
static int number;
static void *owner(void *p)
{
	number = gettid();
#if HELD == 0
	flockfile(f);
#else
	if (ftrylockfile(f)) say("not free");
#endif
	return 0;
}
int main(int argc, char **argv)
{
	pthread_t t;
	f = fopen("/dev/null", "r");
	pthread_create(&t, 0, owner, 0);
	pthread_join(t, 0);
	/* The number of a thread is the first word of its record that has it. */
	int *own = (void *)pthread_self();
	while (*own != gettid()) own++;
	*own = number;
	say(ftrylockfile(f) ? "locked" : "taken");
	_exit(0);
}

#elif defined THREAD /* end of a thread, including optional cleanups */
static pthread_key_t key;
static tss_t tss;
static pthread_mutex_t m;
static void bye(void *p) { say(p); }
static void *run(void *p)
{
#if THREAD < 4
	pthread_key_create(&key, bye);
	pthread_setspecific(key, "value of the key");
#endif
#if THREAD == 1
	pthread_exit(0);
#elif THREAD == 2
	for (;;) pause();
#elif THREAD == 4
	pthread_mutex_lock(&m);
#elif THREAD == 5
	tss_create(&tss, bye);
	tss_set(tss, "value of the tss");
#elif THREAD == 6
	pthread_cleanup_push(bye, "handler");
	pthread_exit(0);
	pthread_cleanup_pop(0);
#endif
	return 0;
}
int main(int argc, char **argv)
{
	pthread_t t;
	pthread_mutexattr_t a;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_setrobust(&a, PTHREAD_MUTEX_ROBUST);
	pthread_mutex_init(&m, &a);
#if THREAD == 3
	run(0);
	pthread_exit(0);
#endif
	pthread_create(&t, 0, run, 0);
#if THREAD == 2
	usleep(20000);
	pthread_cancel(t);
#endif
	pthread_join(t, 0);
#if THREAD == 4
	say(pthread_mutex_lock(&m) == EOWNERDEAD ? "owner died" : "no owner");
#endif
	say("end");
	return 0;
}
#endif

/* Start-up and termination. The argument selects one ending. */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>

static void say(const char *s) { write(1, s, strlen(s)); write(1, "\n", 1); }
static int quick;
static void one(void) { say("handler one"); }
static void two(void) { say("handler two"); atexit(one); }
static void again(void) { say("exit inside a handler"); exit(9); }
static void leave(void) { say("_exit inside a handler"); _exit(4); }
static void jumper(void) { say("quick"); }
static void nested(void) { say("quick nested"); at_quick_exit(jumper); }
static volatile int ending;
static void slow(void) { ending = 1; say("slow handler"); usleep(100000); say("slow done"); }
static void *ender(void *a) { exit((int)(long)a); }
static void *waiter(void *a) { for (;;) pause(); }
static void *last(void *a) { usleep(20000); say("last thread"); return 0; }
static void closer(void *p) { say("tsd"); }
static void many(void) { static int n; if (++n == 100) say("hundredth"); }
static void print(void) { printf("from handler"); }
static void onsig(int s) { say("signal"); exit(6); }

/* Allow no more than it takes to write and to end. The layout of linux/filter.h. */
struct rule { unsigned short code; unsigned char yes, no; unsigned k; };
#define ALLOW(n) {0x15, 0, 1, n}, {0x06, 0, 0, 0x7fff0000}
static int confine(void)
{
	struct rule f[] = {{0x20, 0, 0, 0}, ALLOW(SYS_write), ALLOW(SYS_writev), ALLOW(SYS_exit), ALLOW(SYS_exit_group),
		{0x06, 0, 0, 0x80000000}};
	struct { unsigned short n; struct rule *f; } p = {sizeof f / sizeof *f, f};
	return prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, 2, &p);
}

__attribute__((constructor(101))) static void c1(void) { say("ctor 101"); }
__attribute__((constructor)) static void c2(void) { say("ctor"); atexit(one); }
__attribute__((destructor(101))) static void d1(void) { say("dtor 101"); }
__attribute__((destructor)) static void d2(void) { say("dtor"); }
#ifdef OWN_INIT
void _init(void) { say("_init"); }
void _fini(void) { say("_fini"); }
#endif

int main(int argc, char **argv)
{
	const char *m = argv[1];
	pthread_t t;
	pthread_key_t k;
	setvbuf(stdout, 0, _IOFBF, 4096);
	printf("buffered %d %s;", argc, m);
	if (!strcmp(m, "return")) return 3;
	if (!strcmp(m, "nested")) { atexit(two); exit(5); }
	if (!strcmp(m, "recursive")) { atexit(one); atexit(again); exit(5); }
	if (!strcmp(m, "leave")) { atexit(one); atexit(leave); exit(5); }
	if (!strcmp(m, "quick")) { at_quick_exit(jumper); at_quick_exit(nested); quick_exit(7); }
	if (!strcmp(m, "underscore")) _exit(300);
	if (!strcmp(m, "Exit")) _Exit(-1);
	if (!strcmp(m, "abort")) { signal(SIGABRT, SIG_IGN); abort(); }
	if (!strcmp(m, "concurrent")) { atexit(slow); pthread_create(&t, 0, ender, (void *)8); while (!ending) usleep(1000); exit(9); }
	if (!strcmp(m, "waiting")) { pthread_create(&t, 0, waiter, 0); return 2; }
	if (!strcmp(m, "thread")) { pthread_create(&t, 0, ender, (void *)11); pthread_join(t, 0); }
	if (!strcmp(m, "pthread_exit")) { pthread_key_create(&k, closer); pthread_setspecific(k, &k); pthread_create(&t, 0, last, 0); pthread_exit(0); }
	if (!strcmp(m, "many")) { int r = 0; for (int i = 0; i < 100; i++) r |= atexit(many); printf("%d", r); return 0; }
	if (!strcmp(m, "print")) { atexit(print); return 0; }
	if (!strcmp(m, "signal")) { signal(SIGUSR1, onsig); raise(SIGUSR1); }
	if (!strcmp(m, "filtered")) { atexit(one); return confine() ? 98 : 7; }
	if (!strcmp(m, "closed")) { fclose(stdout); return 1; }
	if (!strcmp(m, "stdin")) { char c; scanf("%c", &c); fflush(stdout); return 0; }
	if (!strcmp(m, "aux")) {
		printf("secure %lu page %lu null %d errno %d;", getauxval(AT_SECURE), getauxval(AT_PAGESZ), getauxval(12345) == 0, errno);
		printf("%s %s %d %s", program_invocation_name, program_invocation_short_name, secure_getenv("X") != 0, getenv("X") ? getenv("X") : "-");
		return 0;
	}
	return 99;
}

/* abort against sigaction, fork and the first process of a PID namespace. */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

static volatile int stop;
static void returns(int s) { (void)s; }
static void *install(void *p)
{
	(void)p;
	while (!stop) { signal(SIGABRT, returns); signal(SIGABRT, SIG_IGN); }
	return 0;
}
static void *copies(void *p)
{
	(void)p;
	while (!stop) { pid_t k = _Fork(); if (!k) { signal(SIGABRT, returns); _exit(0); } if (k > 0) waitpid(k, 0, 0); }
	return 0;
}
static void report(const char *what, int st)
{
	if (WIFSIGNALED(st)) printf("%s: signal %d\n", what, WTERMSIG(st)); else printf("%s: exit %d\n", what, WEXITSTATUS(st));
}
static int first(void *p) { signal(SIGABRT, p); abort(); }

int main(void)
{
	int st, bad = 0;
	/* Another thread keeps installing a handler that returns: abort must win. */
	for (int i = 0; i < 300; i++) {
		pid_t p = fork();
		if (!p) { pthread_t t; alarm(20); pthread_create(&t, 0, install, 0); if (i & 1) usleep(100); abort(); }
		waitpid(p, &st, 0); bad += !WIFSIGNALED(st) || WTERMSIG(st) != SIGABRT;
	}
	printf("handler thread: %d of 300 wrong\n", bad);
	/* A child made while another thread changes the action can change it too. */
	pthread_t t[3]; alarm(60);
	pthread_create(t, 0, install, 0); pthread_create(t + 1, 0, install, 0); pthread_create(t + 2, 0, copies, 0);
	bad = 0;
	for (int i = 0; i < 2000; i++) {
		pid_t p = _Fork();
		if (!p) { signal(SIGALRM, SIG_DFL); alarm(5); struct sigaction a; sigaction(SIGABRT, 0, &a); abort(); }
		waitpid(p, &st, 0); bad += !WIFSIGNALED(st) || WTERMSIG(st) != SIGABRT;
	}
	stop = 1; for (int i = 0; i < 3; i++) pthread_join(t[i], 0);
	printf("fork: %d of 2000 wrong\n", bad);
	/* The mask must be as before. */
	sigset_t s, was; sigemptyset(&s); sigaddset(&s, SIGUSR2); sigprocmask(SIG_SETMASK, &s, 0);
	signal(SIGABRT, SIG_DFL); sigprocmask(SIG_BLOCK, 0, &was);
	for (int i = 1; i < 65; i++) if (sigismember(&was, i) == 1) printf("blocked %d\n", i);
	static char stack[2][65536];
	void (*const actions[])(int) = {SIG_DFL, SIG_IGN, returns};
	for (int i = 0; i < 3; i++) {
		pid_t p = clone(first, stack[0] + 65536, CLONE_NEWUSER | CLONE_NEWPID | SIGCHLD, (void *)actions[i]);
		if (p < 0) { printf("namespace not available\n"); break; }
		waitpid(p, &st, 0); report("first process", st);
	}
	return 0;
}

/* Thread-specific data: signal handlers that use keys while the interrupted
 * code creates, sets and deletes them, reuse of a key, and other threads. */
#define _GNU_SOURCE
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <sys/time.h>
#include <threads.h>
static pthread_key_t fixed;
static volatile int wrong, ticks;
static int a, b;
static void tick(int s) {
	(void)s;
	void *old = pthread_getspecific(fixed);
	if (old && old != &a && old != &b) wrong++;
	pthread_setspecific(fixed, &b);
	if (pthread_getspecific(fixed) != &b) wrong++;
	pthread_setspecific(fixed, old);
	ticks++;
}
static int destroyed;
static void gone(void *p) { __atomic_fetch_add(&destroyed, *(int *)p, __ATOMIC_SEQ_CST); }
static void *worker(void *arg) {
	int bad = 0;
	static int one = 1;
	pthread_key_t own;
	(void)arg;
	for (int i = 0; i < 20000; i++) {
		if (pthread_key_create(&own, gone)) { bad++; continue; }
		if (pthread_getspecific(own)) bad++;
		pthread_setspecific(own, &bad);
		if (pthread_getspecific(own) != &bad) bad++;
		if (i < 19999) pthread_key_delete(own);
	}
	pthread_setspecific(own, &one);
	return (void *)(long)bad;
}
int main(void) {
	pthread_key_t k, all[200];
	int n = 0, stale = 0, bad = 0;
	pthread_key_create(&fixed, 0);
	pthread_setspecific(fixed, &a);
	struct sigaction act = {.sa_handler = tick};
	sigaction(SIGALRM, &act, 0);
	struct itimerval fast = {{0, 200}, {0, 200}}, off = {{0, 0}, {0, 0}};
	setitimer(ITIMER_REAL, &fast, 0);
	while (ticks < 500) {
		if (pthread_key_create(&k, 0)) wrong++;
		if (pthread_getspecific(k)) stale++;
		pthread_setspecific(k, &a);
		if (pthread_getspecific(k) != &a) wrong++;
		pthread_key_delete(k);
		void *v = pthread_getspecific(fixed);
		if (v != &a) wrong++;
		pthread_setspecific(fixed, &a);
	}
	setitimer(ITIMER_REAL, &off, 0);
	printf("handlers wrong=%d stale=%d value=%d\n", wrong, stale, pthread_getspecific(fixed) == &a);
	pthread_t t[4];
	for (int i = 0; i < 4; i++) pthread_create(t + i, 0, worker, 0);
	for (int i = 0; i < 4; i++) { void *r; pthread_join(t[i], &r); bad += (long)r; }
	printf("threads bad=%d destroyed=%d\n", bad, destroyed);
	while (!pthread_key_create(all + n, 0)) n++;
	printf("limit %d\n", n);
	printf("tss %d %d\n", tss_set(all[0], &a) == thrd_success, tss_get(all[0]) == &a);
	return 0;
}

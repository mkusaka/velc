/* Conditions with each clock that pthread_condattr_setclock accepts. */
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static pthread_mutex_t m;
static pthread_cond_t c;
static int ready;

static void *sender(void *p)
{
	usleep(20000);
	pthread_mutex_lock(&m); ready = 1;
	if (p) pthread_cond_broadcast(&c); else pthread_cond_signal(&c);
	pthread_mutex_unlock(&m);
	return 0;
}
/* The elapsed time only as a verdict, for the output must not vary. */
static int until(int clk, long ms, int *early)
{
	struct timespec a, b, t = {0, 0};
	int bad = clock_gettime(clk, &t);
	t.tv_nsec += ms * 1000000;
	while (t.tv_nsec >= 1000000000) { t.tv_nsec -= 1000000000; t.tv_sec++; }
	while (t.tv_nsec < 0) { t.tv_nsec += 1000000000; t.tv_sec--; }
	clock_gettime(CLOCK_MONOTONIC, &a);
	int r = pthread_cond_timedwait(&c, &m, &t);
	clock_gettime(CLOCK_MONOTONIC, &b);
	/* The coarse clocks run up to 10 ms behind. */
	*early = !bad && ms > 0 && (b.tv_sec - a.tv_sec) * 1000 + (b.tv_nsec - a.tv_nsec) / 1000000 < ms - 11;
	return r;
}

int main(void)
{
	static const int clocks[] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 100, INT_MAX, -1, -6};
	alarm(60); setvbuf(stdout, 0, _IOLBF, 0);
	for (int shared = 0; shared < 2; shared++) for (unsigned i = 0; i < sizeof clocks / sizeof *clocks; i++) {
		int clk = clocks[i], early, got = -1, r;
		pthread_condattr_t a; pthread_t t;
		pthread_condattr_init(&a); pthread_condattr_setpshared(&a, shared);
		r = pthread_condattr_setclock(&a, clk); pthread_condattr_getclock(&a, &got);
		printf("shared %d clock %d: set %d get %d", shared, clk, r, got);
		if (r) { printf("\n"); continue; }
		memset(&c, 0x57, sizeof c); pthread_mutex_init(&m, 0);
		r = pthread_cond_init(&c, &a); printf(" init %d", r);
		if (r) { printf("\n"); continue; }
		printf(" none waiting %d %d", pthread_cond_signal(&c), pthread_cond_broadcast(&c));
		pthread_mutex_lock(&m);
		r = until(clk, -50, &early); printf(" past %d", r);
		r = until(clk, 30, &early); printf(" soon %d early %d", r, early);
		struct timespec w = {-1, 0}; printf(" negative %d", pthread_cond_timedwait(&c, &m, &w));
		w.tv_nsec = 1000000000; printf(" nsec %d", pthread_cond_timedwait(&c, &m, &w));
		for (int all = 0; all < 2; all++) {
			ready = 0; r = 0;
			pthread_create(&t, 0, sender, all ? &all : 0);
			while (!ready) r |= pthread_cond_wait(&c, &m);
			pthread_mutex_unlock(&m); pthread_join(t, 0); pthread_mutex_lock(&m);
			printf(" woken %d", r);
		}
		ready = 0;
		pthread_create(&t, 0, sender, 0);
		r = 0; while (!ready && !r) r = until(clk, 900, &early);
		pthread_mutex_unlock(&m); pthread_join(t, 0);
		printf(" in time %d held %d destroy %d\n", r, pthread_mutex_trylock(&m), pthread_cond_destroy(&c));
		pthread_mutex_unlock(&m);
	}
	return 0;
}

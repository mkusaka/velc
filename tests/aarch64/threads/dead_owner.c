// What is left of a mutex whose owner ended without giving it back. The number of
// that thread must not stay in it, as a later thread can get the same number.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <time.h>
#include <unistd.h>

enum { KINDS = 3, COUNT = 5 };
static pthread_mutex_t m[COUNT];

static struct timespec soon(int ms)
{
	struct timespec t;
	clock_gettime(CLOCK_REALTIME, &t);
	t.tv_nsec += ms * 1000000L;
	t.tv_sec += t.tv_nsec / 1000000000;
	t.tv_nsec %= 1000000000;
	return t;
}

static int within(pthread_mutex_t *p, int ms)
{
	struct timespec t = soon(ms);
	return pthread_mutex_timedlock(p, &t);
}

// 0 and 3 are given back, 1 and 4 not, and 2 has one lock left if it is recursive.
static void *owner(void *unused)
{
	for (int i = 0; i < COUNT; i++)
		pthread_mutex_lock(&m[i]);
	pthread_mutex_unlock(&m[3]);
	if (!pthread_mutex_trylock(&m[2]))
		pthread_mutex_unlock(&m[2]);
	pthread_mutex_unlock(&m[0]);
	pthread_mutex_lock(&m[3]);
	pthread_mutex_unlock(&m[3]);
	usleep(100000);
	return unused;
}

static void *waiter(void *result)
{
	usleep(50000);
	*(int *)result = within(&m[4], 300);
	return 0;
}

int main(void)
{
	for (int shape = 0; shape < 2 * 2 * 2 * KINDS; shape++) {
		int kind = shape % KINDS, inherit = shape / KINDS & 1, robust = shape / KINDS & 2, shared = shape / KINDS & 4;
		pthread_mutexattr_t a;
		pthread_t t[2];
		int waited = -1;
		pthread_mutexattr_init(&a);
		pthread_mutexattr_settype(&a, kind);
		pthread_mutexattr_setprotocol(&a, inherit ? PTHREAD_PRIO_INHERIT : PTHREAD_PRIO_NONE);
		pthread_mutexattr_setrobust(&a, robust ? PTHREAD_MUTEX_ROBUST : PTHREAD_MUTEX_STALLED);
		pthread_mutexattr_setpshared(&a, shared ? PTHREAD_PROCESS_SHARED : PTHREAD_PROCESS_PRIVATE);
		for (int i = 0; i < COUNT; i++)
			pthread_mutex_init(&m[i], &a);
		pthread_create(&t[0], 0, owner, 0);
		pthread_create(&t[1], 0, waiter, &waited);
		pthread_join(t[0], 0);
		printf("type %d%s%s%s: words", kind, inherit ? " inherit" : "", robust ? " robust" : "", shared ? " shared" : "");
		for (int i = 0; i < COUNT - 1; i++)
			printf(" %x", ((unsigned *)&m[i])[1]);
		pthread_join(t[1], 0);
		printf(", waiter %d, next", waited);
		for (int i = 0; i < COUNT; i++) {
			int e = pthread_mutex_trylock(&m[i]);
			printf(" %d", e);
			if (e == 16)
				printf("/%d", within(&m[i], 20));
			else if (!e || e == 130)
				pthread_mutex_unlock(&m[i]);
		}
		puts("");
	}
	return 0;
}

// The thread that is told to be the last may end the barrier at once and use
// its memory for something else. The others must not touch it any more.
// As in musl that is the first thread of a private barrier and the last of a shared one.
// Also what init writes, rounds of one thread, and that a thread which waits for
// pthread_once sleeps.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

enum { THREADS = 4, ROUNDS = 10000 };
static pthread_barrier_t round_start, target;
static int kind, touched, serial;

static void *run(void *unused)
{
	for (int i = 0; i < ROUNDS; i++) {
		if (pthread_barrier_wait(&round_start) == PTHREAD_BARRIER_SERIAL_THREAD) {
			// The others wait for the second start.
			unsigned char *bytes = (void *)&target;
			for (size_t k = 0; i && k < sizeof target; k++)
				touched += bytes[k] != 0xff;
			pthread_barrierattr_t attr;
			pthread_barrierattr_init(&attr);
			pthread_barrierattr_setpshared(&attr, kind);
			pthread_barrier_init(&target, &attr, THREADS);
		}
		pthread_barrier_wait(&round_start);
		if (pthread_barrier_wait(&target) == PTHREAD_BARRIER_SERIAL_THREAD) {
			pthread_barrier_destroy(&target);
			memset(&target, 0xff, sizeof target);
			serial++;
		}
	}
	return unused;
}

static void *come(void *place)
{
	usleep(100000 * *(int *)place);
	*(int *)place = pthread_barrier_wait(&target) == PTHREAD_BARRIER_SERIAL_THREAD;
	return 0;
}

static void order(int shared)
{
	pthread_t threads[THREADS];
	int told[THREADS];
	pthread_barrierattr_t attr;
	pthread_barrierattr_init(&attr);
	pthread_barrierattr_setpshared(&attr, shared);
	pthread_barrier_init(&target, &attr, THREADS);
	for (int i = 0; i < THREADS; i++) {
		told[i] = i;
		pthread_create(&threads[i], 0, come, &told[i]);
	}
	for (int i = 0; i < THREADS; i++)
		pthread_join(threads[i], 0);
	pthread_barrier_destroy(&target);
	printf("shared %d: told in the order of arrival %d %d %d %d\n", shared, told[0], told[1], told[2], told[3]);
}

static void alone(int shared)
{
	int words[sizeof target / sizeof(int)];
	pthread_barrierattr_t attr;
	pthread_barrierattr_init(&attr);
	pthread_barrierattr_setpshared(&attr, shared);
	memset(&target, 0xff, sizeof target);
	pthread_barrier_init(&target, &attr, 3);
	memcpy(words, &target, sizeof words);
	printf("shared %d: words", shared);
	for (size_t i = 0; i < sizeof words / sizeof *words; i++)
		printf(" %x", words[i]);
	pthread_barrier_init(&target, &attr, 1);
	int told = 0;
	for (int i = 0; i < 100; i++)
		told += pthread_barrier_wait(&target) == PTHREAD_BARRIER_SERIAL_THREAD;
	printf(", alone %d, end %d\n", told, pthread_barrier_destroy(&target));
}

static pthread_once_t once = PTHREAD_ONCE_INIT;
static int inside;
static void slow(void)
{
	__atomic_store_n(&inside, 1, __ATOMIC_SEQ_CST);
	usleep(400000);
}

static void *late(void *unused)
{
	struct timespec used;
	while (!__atomic_load_n(&inside, __ATOMIC_SEQ_CST))
		usleep(100);
	pthread_once(&once, slow);
	clock_gettime(CLOCK_THREAD_CPUTIME_ID, &used);
	printf("once: slept %d\n", used.tv_sec == 0 && used.tv_nsec < 100000000);
	return unused;
}

int main(void)
{
	pthread_t waiter;
	alone(0);
	alone(1);
	pthread_create(&waiter, 0, late, 0);
	pthread_once(&once, slow);
	pthread_join(waiter, 0);
	order(0);
	order(1);
	pthread_t threads[THREADS];
	pthread_barrier_init(&round_start, 0, THREADS);
	for (kind = 0; kind < 2; kind++) {
		touched = serial = 0;
		for (int i = 0; i < THREADS; i++)
			pthread_create(&threads[i], 0, run, 0);
		for (int i = 0; i < THREADS; i++)
			pthread_join(threads[i], 0);
		printf("shared %d: %d rounds, %d bytes touched\n", kind, serial, touched);
	}
	return 0;
}

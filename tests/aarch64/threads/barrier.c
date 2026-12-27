// The thread that is told to be the last may end the barrier at once and use
// its memory for something else. The others must not touch it any more.
// As in musl that is the first thread of a private barrier and the last of a shared one.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <string.h>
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

int main(void)
{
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

#include <stddef.h>
#include <stdlib.h>
#include <pthread.h>
#include "part.h"

_Thread_local int part_tls = 7;

static void *run(void *arg)
{
	*(int *)arg = part_tls;
	return NULL;
}

int part_value(void)
{
	char *p = malloc(8);
	int r = p ? 42 : -1;
	free(p);
	return r;
}

/* The initial value as seen by a new thread. */
int part_thread_tls(void)
{
	pthread_t t;
	int seen = -1;
	part_tls = 9;
	if (pthread_create(&t, NULL, run, &seen) || pthread_join(t, NULL))
		return -1;
	return seen;
}

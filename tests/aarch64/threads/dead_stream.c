// A stream that an ended thread had locked with flockfile stays locked for ever, also
// for a later thread that gets the same number. This thread takes that number: it is
// the first word of its record that has the own one.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum { COUNT = 6 };
static FILE *f[COUNT];
static int number;

static void *owner(void *unused)
{
	number = gettid();
	for (int i = 0; i < COUNT; i++)
		if (i & 1 ? ftrylockfile(f[i]) : (flockfile(f[i]), 0))
			puts("not free");
	flockfile(f[1]);
	funlockfile(f[1]);
	funlockfile(f[2]);
	funlockfile(f[0]);
	funlockfile(f[4]);
	flockfile(f[4]);
	// The memory of a closed stream is somebody else's.
	fclose(f[3]);
	char *other = malloc(300);
	memset(other, 0x55, 300);
	f[3] = (void *)other;
	return unused;
}

static void as(int id, const char *who)
{
	int *own = (void *)pthread_self();
	while (*own != gettid())
		own++;
	int before = *own;
	*own = id;
	printf("%s:", who);
	for (int i = 0; i < COUNT; i++) {
		if (i == 3)
			continue;
		int r = ftrylockfile(f[i]);
		printf(" %d", r);
		if (!r)
			funlockfile(f[i]);
	}
	puts("");
	*own = before;
}

int main(void)
{
	for (int i = 0; i < COUNT; i++)
		f[i] = tmpfile();
	pthread_t t;
	pthread_create(&t, 0, owner, 0);
	pthread_join(t, 0);
	int kept = 1;
	for (int i = 0; i < 300; i++)
		kept &= ((char *)f[3])[i] == 0x55;
	printf("other memory kept %d\n", kept);
	as(gettid(), "own number");
	as(number, "number of the ended thread");
	fflush(stdout);
	// exit would wait for the streams that stay locked.
	_exit(0);
}

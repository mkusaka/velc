#include <dlfcn.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include "part.h"

static int at;

static void later(void)
{
	printf(" at=%d\n", at);
}

int main(int argc, char **argv)
{
	volatile double nine = 9;
	if (atexit(later) || sqrt(nine) != 3 || !argv[0])
		return 1;
#ifndef STATIC
	if (dlsym(RTLD_DEFAULT, "part_value") != (void *)part_value)
		return 2;
#endif
	printf("part=%d tls=%d argc=%d", part_value(), part_thread_tls(), argc);
	at = part_tls == 9;
	return 0;
}

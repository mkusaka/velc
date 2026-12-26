#define _GNU_SOURCE 1
#include <fcntl.h>
#include <stdio_ext.h>
#include "../observe.h"

/* What was pending cannot be written while the stream is opened again. A full
   device does it without knowing which system call a library uses. */
int main(void)
{
	FILE *f = fopen("/dev/full", "w");
	SEE(fputs("pending", f)); SEE(__fpending(f));
	int fd = fileno(f);
	SEE(freopen(NULL, "a+e", f) == f); SEE(ferror(f)); SEE(__fpending(f));
	SEE(fcntl(fd, F_GETFD));
	FILE *g = fopen("/dev/full", "w");
	SEE(fputs("pending", g));
	int old = fileno(g);
	SEE(freopen("/dev/null", "r", g) == g); SEE(ferror(g)); SEE(fgetc(g)); SEE(feof(g)); SEE(fileno(g) == old);
	SEE(fclose(g)); SEE(fcntl(old, F_GETFD));
	return 0;
}

/* A large write behind pending bytes that the kernel takes only in part: the
   file may not grow beyond a limit, the device is full, or a pipe is. */
#define _GNU_SOURCE 1
#include <fcntl.h>
#include <signal.h>
#include <stdio_ext.h>
#include <sys/resource.h>
#include "../observe.h"

static void limited(rlim_t limit)
{
	char storage[20], text[40] = {0};
	struct rlimit all, few;
	FILE *f = tmpfile();
	getrlimit(RLIMIT_FSIZE, &all);
	few = all; few.rlim_cur = limit;
	SEE(limit); SEE(setvbuf(f, storage, _IOFBF, sizeof storage)); SEE(fwrite("ABCDE", 1, 5, f)); SEE(__fpending(f));
	/* The output of this test has the same limit, so print later. */
	setrlimit(RLIMIT_FSIZE, &few);
	errno = 0;
	size_t got = fwrite("0123456789abcdefghij", 2, 10, f);
	int error = errno;
	setrlimit(RLIMIT_FSIZE, &all);
	SEE(got); SEE(error); SEE(ferror(f)); SEE(feof(f)); SEE(__fpending(f)); SEE(ftell(f));
	clearerr(f);
	SEE(fflush(f)); SEE(fputs("xy", f)); SEE(fflush(f)); SEE(ftell(f));
	SEE(pread(fileno(f), text, sizeof text, 0));
	BYTES(text, sizeof text);
	SEE(fclose(f));
}

static void full(int blocked)
{
	static char big[70000];
	int p[2] = {-1, -1};
	FILE *f;
	if (blocked) {
		SEE(pipe2(p, O_NONBLOCK)); SEE(fcntl(p[1], F_SETPIPE_SZ, 4096)); SEE(write(p[1], big, 4096)); SEE(write(p[1], big, 1));
		f = fdopen(p[1], "w");
	} else f = fopen("/dev/full", "w");
	SEE(fputs("prefix!", f)); SEE(fwrite(big, 1, sizeof big, f)); SEE(ferror(f)); SEE(feof(f)); SEE(__fpending(f));
	if (blocked) {
		SEE(read(p[0], big, sizeof big));
		clearerr(f);
		SEE(fflush(f)); SEE(fputs("after", f)); SEE(fflush(f)); SEE(read(p[0], big, sizeof big));
		BYTES(big, 12);
		SEE(close(p[0]));
	}
	SEE(fclose(f));
}

int main(void)
{
	signal(SIGXFSZ, SIG_IGN);
	limited(0); limited(2); limited(5); limited(8); limited(24); limited(25);
	full(0); full(1);
	return 0;
}

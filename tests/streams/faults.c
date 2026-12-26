/* Failures and short progress of streams. The kernel gives them all; only
   malloc is replaced. Run with musl and with velc and compare. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/time.h>
#include "../observe.h"

static int deny;
void *__real_malloc(size_t n);
void *__wrap_malloc(size_t n)
{
	if (deny) { errno = ENOMEM; return NULL; }
	return __real_malloc(n);
}

static int feed = -1;
static const char *parts[4];
static int next;
static void tick(int signal)
{
	(void)signal;
	int saved = errno;
	if (next < 4 && parts[next] && write(feed, parts[next], strlen(parts[next])) < 0) _exit(98);
	if (next < 4) next++;
	else { close(feed); setitimer(ITIMER_REAL, &(struct itimerval){0}, NULL); }
	errno = saved;
}
/* A pipe that gets a part at each tick, and is closed after the last. */
static FILE *slow(int restart, int mode, const char *a, const char *b, const char *c, const char *d)
{
	int ends[2];
	if (pipe(ends)) _exit(97);
	feed = ends[1];
	parts[0] = a; parts[1] = b; parts[2] = c; parts[3] = d;
	next = 0;
	struct sigaction action = {.sa_handler = tick, .sa_flags = restart ? SA_RESTART : 0};
	sigaction(SIGALRM, &action, NULL);
	FILE *f = fdopen(ends[0], "r");
	if (!f || setvbuf(f, NULL, mode, mode == _IONBF ? 0 : BUFSIZ)) _exit(96);
	struct timeval often = {0, 20000};
	setitimer(ITIMER_REAL, &(struct itimerval){often, often}, NULL);
	return f;
}
static void quiet(void)
{
	setitimer(ITIMER_REAL, &(struct itimerval){0}, NULL);
	signal(SIGALRM, SIG_IGN);
}
static void state(FILE *f)
{
	SEE(!!feof(f)); SEE(!!ferror(f));
}

int main(int argc, char **argv)
{
	if (argc != 2) return 95;
	const char *path = argv[1];
	unsigned char b[8];

	/* Without memory: fdopen keeps the descriptor, fopen releases its own. */
	int fd = open(path, O_RDWR | O_CREAT | O_TRUNC, 0600);
	deny = 1;
	SEE(fdopen(fd, "r+") == NULL);
	deny = 0;
	SEE(write(fd, "abcde", 5)); SEE(close(fd));
	deny = 1;
	SEE(fopen(path, "r+") == NULL);
	deny = 0;
	int again = open(path, O_RDWR);
	SEE(again == fd); SEE(close(again));

	for (int mode = 0; mode < 2; mode++) {
		int kind = mode ? _IOFBF : _IONBF;
		/* Parts that arrive one by one are put together. */
		FILE *f = slow(1, kind, "ab", "c", "de", NULL);
		memset(b, '!', 8);
		SEE(fread(b, 2, 4, f)); BYTES(b, 8); state(f);
		SEE(fread(b, 1, 1, f)); state(f);
		clearerr(f); state(f);
		quiet(); SEE(fclose(f));

		/* A read that a signal interrupts. */
		f = slow(0, kind, "ab", NULL, "cdefgh", NULL);
		memset(b, '!', 8);
		SEE(fread(b, 2, 4, f)); BYTES(b, 8); state(f);
		clearerr(f);
		quiet(); SEE(fclose(f));

		/* The first page of the memory is not there: EIO. */
		f = fopen("/proc/self/mem", "r");
		SEE(setvbuf(f, NULL, kind, kind == _IONBF ? 0 : BUFSIZ));
		memset(b, '!', 8);
		SEE(fread(b, 2, 4, f)); BYTES(b, 8); state(f);
		clearerr(f); state(f);
		SEE(fgetc(f)); state(f);
		SEE(fclose(f));

		/* No room, then room again. */
		f = fopen("/dev/full", "w");
		SEE(setvbuf(f, NULL, kind, kind == _IONBF ? 0 : BUFSIZ));
		SEE(fwrite("XYZuvw", 2, 3, f)); state(f);
		SEE(fflush(f)); state(f);
		clearerr(f);
		SEE(fprintf(f, "%s", "z")); state(f);
		SEE(fflush(f)); state(f);
		SEE(fclose(f));

		/* Room for a part only. The output of this test has the same limit,
		   so print later. */
		f = fopen(path, "r+");
		SEE(setvbuf(f, NULL, kind, kind == _IONBF ? 0 : BUFSIZ));
		struct rlimit all, few;
		getrlimit(RLIMIT_FSIZE, &all);
		few = all; few.rlim_cur = 3;
		signal(SIGXFSZ, SIG_IGN);
		setrlimit(RLIMIT_FSIZE, &few);
		errno = 0;
		size_t wrote = fwrite("XYZuvw", 2, 3, f);
		int first = errno, bad = !!ferror(f);
		errno = 0;
		int flushed = fflush(f), second = errno;
		setrlimit(RLIMIT_FSIZE, &all);
		SEE(wrote); SEE(first); SEE(bad); SEE(flushed); SEE(second); state(f);
		SEE(pread(fileno(f), b, 8, 0)); BYTES(b, 5);
		clearerr(f);
		SEE(fflush(f)); SEE(ftell(f));
		SEE(fputc('z', f)); SEE(fflush(f)); state(f);
		SEE(pread(fileno(f), b, 8, 0)); BYTES(b, 5);

		/* What was read ahead is there, and the position is right. */
		SEE(fseek(f, 0, SEEK_SET));
		memset(b, '!', 8);
		SEE(fread(b, 1, 2, f)); BYTES(b, 8);
		SEE(fgetc(f)); SEE(fgetc(f)); SEE(ftell(f));
		SEE(lseek(fileno(f), 0, SEEK_CUR));
		SEE(fclose(f));
	}
	SEE(unlink(path));
	return 0;
}

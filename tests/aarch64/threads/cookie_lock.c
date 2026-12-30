// Start the first peer inside a callback, with no competing buffer access.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>

static FILE *stream;
static pthread_t peer;
static int stage, acquired, join_inside, sought;
static int step(void) { return __atomic_load_n(&stage, __ATOMIC_ACQUIRE); }

static void *probe(void *arg)
{
	acquired = !ftrylockfile(stream);
	__atomic_store_n(&stage, 1, __ATOMIC_RELEASE);
	if (!join_inside) while (step() != 2) {}
	if (acquired) funlockfile(stream);
	return arg;
}

static ssize_t sink(void *cookie, const char *p, size_t n)
{
	if (!n) return 0;
	if (n != 1 || *p != 'x' || step() || pthread_create(&peer, 0, probe, cookie)) _Exit(11);
	while (!step()) {}
	if (join_inside && pthread_join(peer, 0)) _Exit(12);
	return -1;
}

static void *empty(void *arg) { return arg; }

static int peer_can_lock(void)
{
	if (pthread_create(&peer, 0, probe, 0) || pthread_join(peer, 0)) _Exit(18);
	return acquired;
}

static ssize_t start_peer(void *cookie, const char *p, size_t n)
{
	if (n && peer_can_lock()) _Exit(21);
	return n;
}

static int seek(void *cookie, off_t *off, int whence)
{
	if (!step() || peer_can_lock()) _Exit(22);
	sought = 1;
	return 0;
}

static ssize_t source(void *cookie, char *p, size_t n)
{
	const char **s = cookie;
	if (peer_can_lock()) _Exit(24);
	if (!n || !**s) return 0;
	*p = *(*s)++;
	return 1;
}

static int check(int mode)
{
	if (mode == 5 || mode == 6) {
		join_inside = 1;
		const char *s = "123!";
		stream = fopencookie(&s, "r", (cookie_io_functions_t){.read = source});
		if (!stream) return 25;
		if (mode == 6) flockfile(stream);
		long value = 0;
		if (fscanf(stream, "%ld", &value) != 1 || value != 123 || !step()) return 26;
		if (mode == 6) {
			if (peer_can_lock()) return 27;
			funlockfile(stream);
		}
		return !peer_can_lock() || fgetc(stream) != '!' || fclose(stream);
	}
	if (mode == 4) {
		// The write starts the first peer; seek must still own the lock afterwards.
		join_inside = 1;
		stream = fopencookie(0, "w", (cookie_io_functions_t){.write = start_peer, .seek = seek});
		if (!stream || fputc('x', stream) != 'x' || step()) return 23;
		return fseek(stream, 0, SEEK_SET) || !sought || !peer_can_lock() || fclose(stream);
	}
	if (mode == 1 && (pthread_create(&peer, 0, empty, 0) || pthread_join(peer, 0))) return 13;
	join_inside = mode == 3;
	stream = fopencookie(0, "w", (cookie_io_functions_t){.write = sink});
	if (!stream || setvbuf(stream, 0, _IONBF, 0)) return 14;
	if (mode == 2) {
		flockfile(stream);
		if (ftrylockfile(stream)) return 15;
	}
	int result = fputc('x', stream);
	if (step() != 1) return 16;
	__atomic_store_n(&stage, 2, __ATOMIC_RELEASE);
	if (!join_inside && pthread_join(peer, 0)) return 17;
	int during = acquired;
	join_inside = 1; // Later probes finish without waiting for the caller.
	if (mode == 2) {
		funlockfile(stream);
		if (peer_can_lock()) return 19;
		funlockfile(stream);
	}
	if (!peer_can_lock()) return 20;
	int error = !!ferror(stream);
	printf("mode %d acquired %d result %d error %d\n", mode, during, result, error);
	fflush(stdout);
	fclose(stream);
	return during || result != EOF || !error;
}

int main(void)
{
	// The parent never starts a thread: each child starts in single-thread mode.
	for (int mode = 0; mode < 7; mode++) {
		pid_t pid = fork();
		if (!pid) _Exit(check(mode));
		int status;
		if (pid < 0 || waitpid(pid, &status, 0) != pid || status) return 1;
	}
	return 0;
}

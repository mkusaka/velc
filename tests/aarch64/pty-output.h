#include "../default-stdio/pty-marker.h"
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <time.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

static void pty_fail(pid_t child)
{
	if (child > 0) {
		kill(child, SIGKILL);
		while (waitpid(child, 0, 0) < 0 && errno == EINTR) {}
	}
	_exit(98);
}

static long long pty_ms(pid_t child)
{
	struct timespec t;
	if (clock_gettime(CLOCK_MONOTONIC, &t)) pty_fail(child);
	return t.tv_sec * 1000LL + t.tv_nsec / 1000000;
}

/* Last close can discard pending terminal output. Keep a slave open and
 * append a fresh delimiter after the child exits. */
static size_t pty_output(int master, int slave, pid_t child, int *status,
                         char *out, size_t capacity)
{
	unsigned char marker[PTY_MARKER];
	const size_t len = sizeof marker;
	struct pollfd fds[] = {{master, POLLIN, 0}, {slave, 0, 0}};
	size_t have = 0;
	if (child <= 0 || slave < 0 || master < 0) pty_fail(child);
	long long deadline = pty_ms(child) + 5000;
	for (;;) {
		int left = deadline - pty_ms(child);
		if (left <= 0) pty_fail(child);
		if (child) {
			pid_t done = waitpid(child, status, WNOHANG);
			if (done < 0) pty_fail(child);
			if (done) child = 0, fds[1].events = POLLOUT;
		}
		/* Drain even while waiting for room to write the marker. */
		int ready = poll(fds, 2, child ? 1 : left);
		if (!ready && child) continue;
		if (ready <= 0) pty_fail(child);
		if (fds[1].revents & POLLOUT) {
			pty_marker(marker);
			if (write(slave, marker, len) != (ssize_t)len) _exit(98);
			fds[1].fd = -1;
		} else if (!(fds[0].revents & POLLIN)) pty_fail(child);
		if (fds[0].revents & POLLIN) {
			ssize_t n = read(master, out + have, capacity - have);
			if (n <= 0) pty_fail(child);
			have += n;
			if (fds[1].fd < 0 && have >= len && !memcmp(out + have - len, marker, len))
				return have - len;
		}
	}
}

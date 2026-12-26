/* Writes at an offset, also to a descriptor that appends. */
#define _GNU_SOURCE
#include "gaps.h"
#include <fcntl.h>
#include <sys/uio.h>

static void show(int fd, const char *what, long r)
{
	char b[64] = ""; int e = errno; ssize_t n = pread(fd, b, sizeof b - 1, 0);
	printf("%s %ld errno %d [%.*s] at %ld\n", what, r, r < 0 ? e : 0, (int)(n < 0 ? 0 : n), b, (long)lseek(fd, 0, SEEK_CUR));
}

int main(void)
{
	int flags[] = {0, O_APPEND};
	for (int i = 0; i < 2; i++) {
		int fd = open("/tmp", O_TMPFILE | O_RDWR | flags[i], 0600);
		struct iovec v[2] = {{"AB", 2}, {"C", 1}};
		show(fd, "write", write(fd, "0123456789", 10));
		show(fd, "pwrite", pwrite(fd, "xy", 2, 3));
		show(fd, "pwritev", pwritev(fd, v, 2, 6));
		show(fd, "pwritev2", pwritev2(fd, v, 2, 1, 0));
		show(fd, "pwritev2 append", pwritev2(fd, v, 1, 1, 0x10));
		show(fd, "pwritev2 current", pwritev2(fd, v, 1, -1, 0));
		show(fd, "empty", pwrite(fd, "", 0, 0));
		show(fd, "minus one", pwrite(fd, "z", 1, -1));
		show(fd, "minus two", pwrite(fd, "z", 1, -2));
		show(fd, "vector minus one", pwritev(fd, v, 1, -1));
		show(fd, "fault", pwrite(fd, (void *)8, 1, 0));
		close(fd);
		show(fd, "closed", pwrite(fd, "z", 1, 0));
	}
	int p[2]; pipe(p);
	show(p[1], "pipe", pwrite(p[1], "z", 1, 0));
	int ro = open("/dev/null", O_RDONLY);
	show(ro, "read only", pwrite(ro, "z", 1, 0));
	return 0;
}

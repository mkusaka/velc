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
	/* mknod: kinds, umask, an existing name, bad names and a directory. */
	static const mode_t kinds[] = {0, S_IFREG, S_IFIFO, S_IFSOCK, S_IFDIR, S_IFCHR | S_IFBLK | S_IFLNK};
	char base[] = "/tmp/gapXXXXXX", name[64]; struct stat st; if (!mkdtemp(base)) return 9;
	int dir = open(base, O_RDONLY | O_DIRECTORY); umask(027);
	for (int i = 0; i < 6; i++) for (int at = 0; at < 2; at++) {
		snprintf(name, sizeof name, "%s/%d%d", base, i, at);
		int r = (errno = 0, at ? mknodat(dir, strrchr(name, '/') + 1, kinds[i] | 0666, 0) : mknod(name, kinds[i] | 0666, 0)), e = errno;
		printf("mknod %d %d = %d errno %d mode %o\n", i, at, r, r ? e : 0, stat(name, &st) ? 0 : st.st_mode);
		R("again", at ? mknodat(dir, strrchr(name, '/') + 1, S_IFIFO, 0) : mknod(name, S_IFIFO, 0)); unlink(name);
	}
	R("mknod empty", mknod("", S_IFIFO, 0)); R("mknod address", mknod((char *)1, S_IFIFO, 0)); R("mknodat closed", mknodat(-1, "x", S_IFIFO, 0)); R("mknodat file", mknodat(ro, "x", S_IFIFO, 0));
	rmdir(base);
	return 0;
}

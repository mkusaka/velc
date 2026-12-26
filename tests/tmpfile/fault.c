/* Failures and the visible properties of tmpfile. The same object must print
 * the same lines with every library. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <unistd.h>

static void describe(FILE *f)
{
	char link[64], path[128] = "";
	struct stat st;
	int fd = fileno(f);
	snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
	ssize_t n = readlink(link, path, sizeof path - 1);
	fstat(fd, &st);
	/* The six variable letters are not part of the comparison. */
	printf("name %.13s length %zd end %s\n", path, n, n > 10 ? path + n - 10 : "");
	printf("mode %o links %lu size %ld flags %x cloexec %d\n", st.st_mode,
	       (unsigned long)st.st_nlink, (long)st.st_size, fcntl(fd, F_GETFL),
	       fcntl(fd, F_GETFD));
}

int main(void)
{
	struct rlimit old, low;
	umask(022);
	errno = 71;
	FILE *f = tmpfile();
	printf("made %d errno %d\n", !!f, errno);
	if (!f)
		return 1;
	describe(f);
	printf("write %d\n", fputs("text", f));
	rewind(f);
	int c = fgetc(f);
	printf("read %c close %d\n", c, fclose(f));

	umask(0777);
	f = tmpfile();
	if (f) {
		describe(f);
		fclose(f);
	}
	umask(022);

	getrlimit(RLIMIT_NOFILE, &old);
	low = old;
	low.rlim_cur = 3;
	for (int i = 3; i < 64; i++)
		close(i);
	setrlimit(RLIMIT_NOFILE, &low);
	errno = 71;
	f = tmpfile();
	printf("no descriptor: made %d errno %d\n", !!f, errno);
	setrlimit(RLIMIT_NOFILE, &old);
	f = tmpfile();
	printf("again: made %d\n", !!f);
	return f ? fclose(f) : 1;
}

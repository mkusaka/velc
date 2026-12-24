/* Appends keep their order on a descriptor that is opened again as soon as the
 * result of an operation on the file before it is known. musl can lose the
 * order here, so only velc has to report 0. */
#define _GNU_SOURCE
#include <aio.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
static struct aiocb request(int fd, const char *text) {
	return (struct aiocb){.aio_fildes = fd, .aio_buf = (void *)text, .aio_nbytes = 1, .aio_sigevent.sigev_notify = SIGEV_NONE};
}
static void finish(struct aiocb *cb) { while (aio_error(cb) == EINPROGRESS); aio_return(cb); }
int main(void) {
	static const char digits[] = "0123456789abcdef";
	int wrong = 0;
	for (int round = 0; round < 400; round++) {
		int null = open("/dev/null", O_RDWR);
		struct aiocb before = request(null, digits), a[16];
		aio_write(&before);
		finish(&before);
		close(null);
		int file = open("/tmp", O_TMPFILE | O_RDWR | O_APPEND, 0600);
		if (file != null) return 1;
		for (int i = 0; i < 16; i++) { a[i] = request(file, digits + i); if (aio_write(a + i)) return 2; }
		for (int i = 0; i < 16; i++) finish(a + i);
		char back[17] = "";
		pread(file, back, 16, 0);
		wrong += !!strcmp(back, digits);
		close(file);
	}
	printf("wrong %d\n", wrong);
	return 0;
}

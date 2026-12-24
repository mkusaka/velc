/* Shared by every gap test. A test prints one record per line; the runner
   compares the records of the musl build with those of the velc build. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

/* A successful call may leave any errno. Tests of functions that synchronize
   with other threads define this, because musl then leaves EAGAIN or not
   depending on timing. */
#ifndef ERRNO_ON_FAILURE
#define ERRNO_ON_FAILURE 0
#endif

/* Evaluate an integer expression and print it with the errno it left. */
#define R(label, expr)                                                         \
	do {                                                                   \
		errno = 0;                                                     \
		long long r_ = (long long)(expr);                              \
		int e_ = errno;                                                \
		if (ERRNO_ON_FAILURE && r_ >= 0) printf("%s = %lld\n", label, r_); \
		else printf("%s = %lld errno %d\n", label, r_, e_);            \
	} while (0)
/* The same for a string or null result. */
#define S(label, expr)                                                         \
	do {                                                                   \
		errno = 0;                                                     \
		const char *r_ = (expr);                                       \
		int e_ = errno;                                                \
		printf("%s = %s errno %d\n", label, r_ ? r_ : "(null)", e_);   \
	} while (0)

static inline void put(const char *path, const char *text)
{
	int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
	if (fd < 0 || write(fd, text, strlen(text)) != (ssize_t)strlen(text)) {
		printf("fixture %s failed %d\n", path, errno);
		exit(9);
	}
	close(fd);
}

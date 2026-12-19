#ifndef VELC_POLL_H
#define VELC_POLL_H
#include <features.h>
typedef unsigned long nfds_t;
struct pollfd { int fd; short events; short revents; };
#define POLLIN 1
#define POLLPRI 2
#define POLLOUT 4
#define POLLERR 8
#define POLLHUP 16
#define POLLNVAL 32
#define POLLRDNORM 64
#define POLLRDBAND 128
#define POLLWRNORM 256
#define POLLWRBAND 512
#ifdef _GNU_SOURCE
#define POLLRDHUP 0x2000
#endif
#ifdef _GNU_SOURCE
#include <signal.h>
#include <bits/timespec.h>
#endif
__VELC_BEGIN
int poll(struct pollfd *, nfds_t, int);
#ifdef _GNU_SOURCE
int ppoll(struct pollfd *, nfds_t, const struct timespec *, const sigset_t *);
#endif
__VELC_END
#endif

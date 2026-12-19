#ifndef VELC_MQUEUE_H
#define VELC_MQUEUE_H
#include <features.h>
#include <bits/timespec.h>
#include <sys/types.h>
typedef int mqd_t;
struct mq_attr {
    long mq_flags, mq_maxmsg, mq_msgsize, mq_curmsgs, __unused[4];
};
__VELC_BEGIN
int mq_close(mqd_t);
int mq_getattr(mqd_t, struct mq_attr *);
mqd_t mq_open(const char *, int, ...);
ssize_t mq_receive(mqd_t, char *, size_t, unsigned *);
int mq_send(mqd_t, const char *, size_t, unsigned);
int mq_setattr(mqd_t, const struct mq_attr *, struct mq_attr *);
ssize_t mq_timedreceive(mqd_t, char *, size_t, unsigned *, const struct timespec *);
int mq_timedsend(mqd_t, const char *, size_t, unsigned, const struct timespec *);
int mq_unlink(const char *);
__VELC_END
#endif

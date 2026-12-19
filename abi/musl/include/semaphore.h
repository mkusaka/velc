#ifndef VELC_SEMAPHORE_H
#define VELC_SEMAPHORE_H
#include <features.h>
#include <bits/timespec.h>
typedef struct { volatile int __opaque[8]; } sem_t;
#define SEM_FAILED ((sem_t *)0)
__VELC_BEGIN
int sem_destroy(sem_t *);
int sem_getvalue(sem_t *, int *);
int sem_init(sem_t *, int, unsigned);
int sem_post(sem_t *);
int sem_timedwait(sem_t *, const struct timespec *);
int sem_trywait(sem_t *);
int sem_wait(sem_t *);
sem_t *sem_open(const char *, int, ...);
int sem_close(sem_t *);
int sem_unlink(const char *);
__VELC_END
#endif

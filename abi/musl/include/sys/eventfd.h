#ifndef VELC_SYS_EVENTFD_H
#define VELC_SYS_EVENTFD_H
#include <stdint.h>
#include <fcntl.h>
typedef uint64_t eventfd_t;
#define EFD_CLOEXEC O_CLOEXEC
#define EFD_NONBLOCK O_NONBLOCK
#define EFD_SEMAPHORE 1
__VELC_BEGIN
int eventfd(unsigned int, int);
int eventfd_read(int, eventfd_t *);
int eventfd_write(int, eventfd_t);
__VELC_END
#endif

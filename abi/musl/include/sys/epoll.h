#ifndef VELC_SYS_EPOLL_H
#define VELC_SYS_EPOLL_H
#include <stdint.h>
#include <fcntl.h>
#include <bits/sigset.h>
#include <sys/ioctl.h>
#define EPOLLIN 0x001
#define EPOLLPRI 0x002
#define EPOLLOUT 0x004
#define EPOLLERR 0x008
#define EPOLLHUP 0x010
#define EPOLLNVAL 0x020
#define EPOLLRDNORM 0x040
#define EPOLLRDBAND 0x080
#define EPOLLWRNORM 0x100
#define EPOLLWRBAND 0x200
#define EPOLLMSG 0x400
#define EPOLLRDHUP 0x2000
#define EPOLLEXCLUSIVE (1U<<28)
#define EPOLLWAKEUP (1U<<29)
#define EPOLLONESHOT (1U<<30)
#define EPOLLET (1U<<31)
#define EPOLL_CLOEXEC O_CLOEXEC
#define EPOLL_NONBLOCK O_NONBLOCK
#define EPOLL_CTL_ADD 1
#define EPOLL_CTL_DEL 2
#define EPOLL_CTL_MOD 3
enum EPOLL_EVENTS { __EPOLL_DUMMY };
typedef union epoll_data {void *ptr; int fd; uint32_t u32; uint64_t u64;} epoll_data_t;
struct __attribute__((packed)) epoll_event { uint32_t events; epoll_data_t data; };
struct epoll_params {uint32_t busy_poll_usecs; uint16_t busy_poll_budget; uint8_t prefer_busy_poll, __pad;};
#define EPOLL_IOC_TYPE 0x8a
/* Linux x86-64 uses the 8-byte epoll_params payload. */
#define EPIOCSPARAMS ((unsigned long)0x40088a01)
#define EPIOCGPARAMS ((unsigned long)0x80088a02)
__VELC_BEGIN
int epoll_create(int);
int epoll_create1(int);
int epoll_ctl(int, int, int, struct epoll_event *);
int epoll_wait(int, struct epoll_event *, int, int);
int epoll_pwait(int, struct epoll_event *, int, int, const sigset_t *);
__VELC_END
#endif

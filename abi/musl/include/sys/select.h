#ifndef VELC_SYS_SELECT_H
#define VELC_SYS_SELECT_H
#include <bits/timespec.h>
#include <bits/sigset.h>
#include <sys/time.h>
#define FD_SETSIZE 1024
typedef unsigned long fd_mask;
typedef struct { unsigned long fds_bits[16]; } fd_set;
#ifdef __VELC_EXT
#define NFDBITS 64
#endif
#define FD_ZERO(s) do { fd_set *__set=(s); for (int __n=0;__n<16;++__n) __set->fds_bits[__n]=0; } while(0)
#define FD_SET(d,s) ((s)->fds_bits[(unsigned)(d)>>6] |= 1UL << ((d)&63))
#define FD_CLR(d,s) ((s)->fds_bits[(unsigned)(d)>>6] &= ~(1UL << ((d)&63)))
#define FD_ISSET(d,s) (!!((s)->fds_bits[(unsigned)(d)>>6] & (1UL << ((d)&63))))
__VELC_BEGIN
int select(int, fd_set *__restrict, fd_set *__restrict, fd_set *__restrict, struct timeval *__restrict);
int pselect(int, fd_set *__restrict, fd_set *__restrict, fd_set *__restrict, const struct timespec *__restrict, const sigset_t *__restrict);
__VELC_END
#endif

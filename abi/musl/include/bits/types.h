#ifndef VELC_BITS_TYPES_H
#define VELC_BITS_TYPES_H
#include <features.h>
#include <stddef.h>
/* Fixed Linux x86-64 LP64 widths. No host header lookups. */
typedef long ssize_t;
typedef long off_t;
typedef long time_t;
typedef long suseconds_t;
typedef long clock_t;
typedef long blksize_t;
typedef long blkcnt_t;
typedef unsigned long ino_t;
typedef unsigned long dev_t;
typedef unsigned long nlink_t;
typedef unsigned mode_t;
typedef unsigned uid_t;
typedef unsigned gid_t;
typedef int pid_t;
typedef unsigned id_t;
typedef int clockid_t;
typedef void *timer_t;
typedef unsigned useconds_t;
typedef unsigned socklen_t;
typedef unsigned short sa_family_t;
#endif

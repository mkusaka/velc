#ifndef VELC_SCHED_H
#define VELC_SCHED_H
#include <features.h>
#include <bits/types.h>
#include <stddef.h>
#include <bits/timespec.h>
typedef struct cpu_set_t { unsigned long __bits[16]; } cpu_set_t;
#define CPU_SETSIZE 1024
__VELC_BEGIN
int sched_getaffinity(pid_t, size_t, cpu_set_t *);
struct sched_param;
int sched_getparam(pid_t, struct sched_param *);
int sched_getscheduler(pid_t);
int sched_setparam(pid_t, const struct sched_param *);
int sched_setscheduler(pid_t, int, const struct sched_param *);
int sched_yield(void);
int sched_get_priority_min(int);
int sched_get_priority_max(int);
int sched_rr_get_interval(pid_t, struct timespec *);
#ifdef _GNU_SOURCE
int sched_getcpu(void);
int sched_setaffinity(pid_t, size_t, const cpu_set_t *);
int __sched_cpucount(size_t, const cpu_set_t *);
#define CPU_COUNT_S(size,set) __sched_cpucount((size),(set))
#define CPU_COUNT(set) CPU_COUNT_S(sizeof(cpu_set_t),(set))
#endif
__VELC_END
struct sched_param {
    int sched_priority;
    int __reserved;
    unsigned long __space[4];
    int __reserved_tail;
};
#define SCHED_OTHER 0
#define SCHED_FIFO 1
#define SCHED_RR 2
#define SCHED_BATCH 3
#define SCHED_IDLE 5
#define SCHED_DEADLINE 6
#define SCHED_RESET_ON_FORK 0x40000000
#endif

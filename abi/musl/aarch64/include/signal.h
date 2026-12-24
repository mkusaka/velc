#ifndef VELC_SIGNAL_H
#define VELC_SIGNAL_H
#include <features.h>
#include <bits/types.h>
#include <bits/timespec.h>
typedef int sig_atomic_t;
#define SIG_ERR ((void (*)(int))-1)
#define SIG_DFL ((void (*)(int))0)
#define SIG_IGN ((void (*)(int))1)
#define SIGHUP 1
#define SIGINT 2
#define SIGQUIT 3
#define SIGILL 4
#define SIGTRAP 5
#define SIGABRT 6
#define SIGBUS 7
#define SIGFPE 8
#define SIGKILL 9
#define SIGUSR1 10
#define SIGSEGV 11
#define SIGUSR2 12
#define SIGPIPE 13
#define SIGALRM 14
#define SIGTERM 15
#define SIGSTKFLT 16
#define SIGCHLD 17
#define SIGCONT 18
#define SIGSTOP 19
#define SIGTSTP 20
#define SIGTTIN 21
#define SIGTTOU 22
#define SIGURG 23
#define SIGXCPU 24
#define SIGXFSZ 25
#define SIGVTALRM 26
#define SIGPROF 27
#define SIGWINCH 28
#define SIGIO 29
#define SIGPWR 30
#define SIGSYS 31
#define SIGIOT SIGABRT
#define SIGPOLL SIGIO
#define SIGUNUSED SIGSYS
#ifdef __VELC_POSIX
#include <bits/sigset.h>
#define SIG_HOLD ((void (*)(int))2)
typedef struct sigaltstack { void *ss_sp; int ss_flags; size_t ss_size; } stack_t;
#include <bits/ucontext.h>
union sigval { int sival_int; void *sival_ptr; };
#include <pthread.h>
struct sigevent {
    union sigval sigev_value;
    int sigev_signo, sigev_notify;
    union {
        unsigned char __pad[48];
        pid_t sigev_notify_thread_id;
        struct {
            void (*sigev_notify_function)(union sigval);
            pthread_attr_t *sigev_notify_attributes;
        } __sev_thread;
    } __sev_fields;
};
#define sigev_notify_thread_id __sev_fields.sigev_notify_thread_id
#define sigev_notify_function __sev_fields.__sev_thread.sigev_notify_function
#define sigev_notify_attributes __sev_fields.__sev_thread.sigev_notify_attributes
#define SIGEV_SIGNAL 0
#define SIGEV_NONE 1
#define SIGEV_THREAD 2
#define SIGEV_THREAD_ID 4
typedef struct {
    int si_signo, si_errno, si_code;
    union {
        unsigned char __padding[112];
        struct { pid_t pid; uid_t uid; } sender;
        struct { int id, missed; } timer;
        struct { unsigned long first; union sigval value; } queue;
        struct { unsigned long first; int status; clock_t user, system; } child;
        struct {
            void *address;
            short lsb;
            union { struct { void *lower, *upper; } bound; unsigned key; } detail;
        } fault;
        struct { long band; int fd; } io;
        struct { void *address; int call; unsigned arch; } syscall_detail;
    } __event;
} siginfo_t;
#define si_pid __event.sender.pid
#define si_uid __event.sender.uid
#define si_timerid __event.timer.id
#define si_overrun __event.timer.missed
#define si_status __event.child.status
#define si_utime __event.child.user
#define si_stime __event.child.system
#define si_value __event.queue.value
#define si_int si_value.sival_int
#define si_ptr si_value.sival_ptr
#define si_addr __event.fault.address
#define si_addr_lsb __event.fault.lsb
#define si_lower __event.fault.detail.bound.lower
#define si_upper __event.fault.detail.bound.upper
#define si_pkey __event.fault.detail.key
#define si_band __event.io.band
#define si_fd __event.io.fd
#define si_call_addr __event.syscall_detail.address
#define si_syscall __event.syscall_detail.call
#define si_arch __event.syscall_detail.arch
struct sigaction {
    union {
        void (*one)(int);
        void (*three)(int, siginfo_t *, void *);
    } __action;
    sigset_t sa_mask;
    int sa_flags;
    void (*sa_restorer)(void);
};
#define sa_handler __action.one
#define sa_sigaction __action.three
#define SIG_BLOCK 0
#define SIG_UNBLOCK 1
#define SIG_SETMASK 2
#define SA_NOCLDSTOP 1
#define SA_NOCLDWAIT 2
#define SA_SIGINFO 4
#define SA_RESTORER 0x04000000
#define SA_ONSTACK 0x08000000
#define SA_RESTART 0x10000000
#define SA_NODEFER 0x40000000
#define SA_RESETHAND 0x80000000
#define SS_ONSTACK 1
#define SS_DISABLE 2
#define SS_AUTODISARM (1U << 31)
#define MINSIGSTKSZ 6144
#define SIGSTKSZ 12288
#define CLD_EXITED 1
#define CLD_KILLED 2
#define CLD_DUMPED 3
#define CLD_TRAPPED 4
#define CLD_STOPPED 5
#define CLD_CONTINUED 6
#define SI_USER 0
#define SI_KERNEL 128
#define SI_QUEUE (-1)
#define SI_TIMER (-2)
#define SI_TKILL (-6)
#endif
#define SIGRTMIN (__libc_current_sigrtmin())
#define SIGRTMAX (__libc_current_sigrtmax())
__VELC_BEGIN
int raise(int);
void (*signal(int, void (*)(int)))(int);
#ifdef __VELC_POSIX
#if defined(_XOPEN_SOURCE) || defined(_BSD_SOURCE) || defined(_GNU_SOURCE)
int killpg(pid_t, int);
#endif
int kill(pid_t, int);
int sigqueue(pid_t, int, union sigval);
void psignal(int, const char *);
void psiginfo(const siginfo_t *, const char *);
int sigemptyset(sigset_t *);
int sigfillset(sigset_t *);
int sigaddset(sigset_t *, int);
int sigdelset(sigset_t *, int);
int sigismember(const sigset_t *, int);
int sigpending(sigset_t *);
int sigwait(const sigset_t *__restrict, int *__restrict);
int sigtimedwait(const sigset_t *__restrict, siginfo_t *__restrict, const struct timespec *__restrict);
int sigwaitinfo(const sigset_t *__restrict, siginfo_t *__restrict);
int sigsuspend(const sigset_t *);
int sigprocmask(int, const sigset_t *__restrict, sigset_t *__restrict);
int pthread_sigmask(int, const sigset_t *__restrict, sigset_t *__restrict);
#ifdef _GNU_SOURCE
int sigorset(sigset_t *, const sigset_t *, const sigset_t *);
int sigandset(sigset_t *, const sigset_t *, const sigset_t *);
int sigisemptyset(const sigset_t *);
#endif
int sigaction(int, const struct sigaction *__restrict, struct sigaction *__restrict);
int sigaltstack(const stack_t *__restrict, stack_t *__restrict);
#endif
#if defined(_XOPEN_SOURCE) || defined(_BSD_SOURCE) || defined(_GNU_SOURCE)
int sighold(int);
int sigignore(int);
int siginterrupt(int, int);
int sigpause(int);
int sigrelse(int);
void (*sigset(int, void (*)(int)))(int);
#endif
#ifdef __VELC_EXT
void (*bsd_signal(int, void (*)(int)))(int);
#endif
int __libc_current_sigrtmin(void);
int __libc_current_sigrtmax(void);
__VELC_END
#endif

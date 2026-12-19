#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <unistd.h>
#define OWN_PIDFD 198
#define X64_PIDFD_SEND_SIGNAL 424
static pid_t leader;
static void __attribute__((constructor)) capture(void) { leader = getpid(); }
int __wrap_kill(pid_t pid, int sig)
{
    if (pid != leader || (sig != 0 && sig != SIGTERM)) {
        errno = EPERM;
        return -1;
    }
    return (int)syscall(X64_PIDFD_SEND_SIGNAL, OWN_PIDFD, sig, 0L, 0L);
}

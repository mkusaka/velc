#ifndef VELC_SYS_WAIT_H
#define VELC_SYS_WAIT_H
#include <features.h>
#include <bits/types.h>
#ifdef __VELC_POSIX
#include <signal.h>
#endif
#ifdef __VELC_EXT
#include <sys/resource.h>
#endif
typedef enum { P_ALL, P_PID, P_PGID, P_PIDFD } idtype_t;
#define WNOHANG 1
#define WUNTRACED 2
#define WSTOPPED 2
#define WEXITED 4
#define WCONTINUED 8
#define WNOWAIT 0x01000000
#define WEXITSTATUS(s) (((unsigned)(s)>>8)&255)
#define WTERMSIG(s) ((s)&127)
#define WSTOPSIG(s) WEXITSTATUS(s)
#define WIFEXITED(s) (WTERMSIG(s)==0)
#define WIFSIGNALED(s) ((((unsigned)(s)&127)-1)<126U)
#define WIFSTOPPED(s) (((s)&255)==127)
#define WIFCONTINUED(s) ((s)==65535)
#define WCOREDUMP(s) ((s)&128)
__VELC_BEGIN
pid_t wait(int *);
pid_t waitpid(pid_t, int *, int);
#ifdef __VELC_POSIX
int waitid(idtype_t, id_t, siginfo_t *, int);
#endif
#ifdef __VELC_EXT
pid_t wait3(int *, int, struct rusage *);
pid_t wait4(pid_t, int *, int, struct rusage *);
#endif
__VELC_END
#endif

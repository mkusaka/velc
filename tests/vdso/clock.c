/* The clocks have to come from the vDSO. A child in which the kernel refuses the system calls reads them through
   the library. A library that does not find the function of the vDSO, or finds another one, fails here; everywhere
   else it only is slower. Status 77: the kernel of this machine has no vDSO, or its vDSO makes the system call. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/auxv.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

/* As in linux/filter.h and linux/seccomp.h, which not every machine that runs this has. */
struct step { uint16_t code; uint8_t yes, no; uint32_t k; };
struct program { unsigned short count; const struct step *steps; };
enum { LOAD = 0x20, EQUAL = 0x15, RETURN = 0x06, NUMBER = 0, FILTER = 2 };
#define ERROR 0x00050000u
#define ALLOW 0x7fff0000u
#define REFUSE(n) {EQUAL, 0, 1, n}, {RETURN, 0, 0, ERROR | EPERM}

static int refuse(void)
{
	static const struct step steps[] = {
		{LOAD, 0, 0, NUMBER},
		REFUSE(SYS_clock_gettime),
		REFUSE(SYS_gettimeofday),
#ifdef SYS_time
		REFUSE(SYS_time),
#endif
		{RETURN, 0, 0, ALLOW},
	};
	const struct program program = {sizeof steps / sizeof *steps, steps};
	struct timespec t;
	if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, FILTER, &program)) return 0;
	errno = 0;
	return syscall(SYS_clock_gettime, CLOCK_REALTIME, &t) == -1 && errno == EPERM;
}

/* From the time that the system call gave before to one minute later. */
static int near(const struct timespec *before, long sec, long nsec)
{
	return nsec >= 0 && nsec < 1000000000 && (sec > before->tv_sec || (sec == before->tv_sec && nsec >= before->tv_nsec))
	       && sec - before->tv_sec < 60;
}

static int child(const struct timespec *real, const struct timespec *mono)
{
	struct timespec t = {-1, -1};
	struct timeval v = {-1, -1};
	if (!refuse()) return 9;
	errno = 0;
	if (clock_gettime(CLOCK_REALTIME, &t)) return 1;
	if (!near(real, t.tv_sec, t.tv_nsec)) return 2;
	t = (struct timespec){-1, -1};
	if (clock_gettime(CLOCK_MONOTONIC, &t)) return 3;
	if (!near(mono, t.tv_sec, t.tv_nsec)) return 4;
	/* Microseconds: compared with the second before. */
	struct timespec whole = {real->tv_sec, 0};
	if (gettimeofday(&v, 0) || !near(&whole, v.tv_sec, v.tv_usec * 1000)) return 5;
	if (!timespec_get(&t, TIME_UTC) || !near(real, t.tv_sec, t.tv_nsec)) return 6;
	return errno ? 7 : 0;
}

int main(void)
{
	struct timespec real, mono;
	int status;
	if (!getauxval(AT_SYSINFO_EHDR)) { puts("no vDSO"); return 77; }
	if (syscall(SYS_clock_gettime, CLOCK_REALTIME, &real) || syscall(SYS_clock_gettime, CLOCK_MONOTONIC, &mono)) return 10;
	pid_t p = fork();
	if (!p) _exit(child(&real, &mono));
	if (p < 0 || waitpid(p, &status, 0) != p) return 11;
	if (WIFSIGNALED(status)) { printf("signal %d\n", WTERMSIG(status)); return 12; }
	printf("step %d\n", WEXITSTATUS(status));
	return WEXITSTATUS(status) ? 13 : 0;
}

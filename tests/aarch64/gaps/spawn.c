/* Signal masks and actions that a new program gets: posix_spawn attributes,
   and a program that starts with every signal blocked. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <pthread.h>
#include <spawn.h>
#include <sys/syscall.h>

extern char **environ;
static void nothing(int s) { (void)s; }
static void *sleeper(void *p) { (void)p; for (;;) pause(); return 0; }
static void *setter(void *p) { (void)p; return (void *)(long)setgid(getgid()); }
static void *canceler(void *p) { void *r = 0; pthread_t t = *(pthread_t *)p; usleep(20000); pthread_cancel(t); pthread_join(t, &r); printf("main canceled %d\n", r == PTHREAD_CANCELED); exit(7); }
static void masks(const char *label)
{
	char line[256]; FILE *f = fopen("/proc/self/status", "r");
	while (f && fgets(line, sizeof line, f)) if (!strncmp(line, "SigBlk", 6) || !strncmp(line, "SigIgn", 6)) printf("%s %s", label, line);
	if (f) fclose(f);
}
static void show(const char *label, int status) { if (WIFSIGNALED(status)) printf("%s signal %d\n", label, WTERMSIG(status)); else printf("%s exit %d\n", label, WEXITSTATUS(status)); fflush(stdout); }

/* The masks of a program that posix_spawn started. */
static void spawn(const char *label, int flags, const sigset_t *mask, const sigset_t *defaults, int search)
{
	posix_spawnattr_t a; pid_t pid = -1; int status = 0; char *argv[] = {"spawn", (char *)label, 0};
	posix_spawnattr_init(&a); posix_spawnattr_setflags(&a, flags); if (mask) posix_spawnattr_setsigmask(&a, mask); if (defaults) posix_spawnattr_setsigdefault(&a, defaults);
	fflush(stdout); int e = (search ? posix_spawnp : posix_spawn)(&pid, "/proc/self/exe", 0, &a, argv, environ);
	if (pid > 0) { waitpid(pid, &status, 0); show(label, status); } printf("%s result %d\n", label, e); posix_spawnattr_destroy(&a);
}
/* The same after the caller itself blocked the raw mask. */
static void inherit(const char *label, uint64_t raw)
{
	int status; fflush(stdout); pid_t pid = fork();
	if (!pid) { char *argv[] = {"spawn", (char *)label, 0}; syscall(SYS_rt_sigprocmask, SIG_SETMASK, &raw, 0, 8); execve("/proc/self/exe", argv, environ); _exit(99); }
	waitpid(pid, &status, 0); show(label, status);
}

int main(int argc, char **argv)
{
	setvbuf(stdout, 0, _IOLBF, 0);
	if (argc > 1) {
		sigset_t alarm_only; sigemptyset(&alarm_only); sigaddset(&alarm_only, SIGALRM); struct sigaction sa = {.sa_handler = nothing}; pthread_t t; void *r = 0;
		masks(argv[1]); if (strncmp(argv[1], "start", 5)) return 0;
		sigprocmask(SIG_UNBLOCK, &alarm_only, 0); alarm(3); masks("after sigprocmask");
		if (strstr(argv[1], "handler")) { sa.sa_handler = SIG_IGN; sigaction(SIGUSR1, &sa, 0); masks("after ignore"); sa.sa_handler = nothing; sigaction(SIGUSR1, &sa, 0); masks("after handler"); }
		if (strstr(argv[1], "thread")) { R("create", pthread_create(&t, 0, sleeper, 0)); masks("after create"); R("cancel", pthread_cancel(t)); R("join", pthread_join(t, &r)); printf("canceled %d\n", r == PTHREAD_CANCELED); }
		if (strstr(argv[1], "ids")) { R("create", pthread_create(&t, 0, setter, 0)); R("join", pthread_join(t, &r)); printf("setgid %ld\n", (long)r); }
		if (strstr(argv[1], "main")) { pthread_t me = pthread_self(); R("create", pthread_create(&t, 0, canceler, &me)); for (;;) pause(); }
		return 0;
	}
	sigset_t full, none, some; memset(&full, 0xff, sizeof full); memset(&none, 0, sizeof none); sigemptyset(&some); sigaddset(&some, SIGUSR1); sigaddset(&some, 35); sigaddset(&some, 64);
	struct sigaction ig = {.sa_handler = SIG_IGN}, h = {.sa_handler = nothing};
	for (int search = 0; search < 2; search++) {
		spawn("plain", 0, &full, &full, search); spawn("mask full", POSIX_SPAWN_SETSIGMASK, &full, 0, search); spawn("mask none", POSIX_SPAWN_SETSIGMASK, &none, 0, search); spawn("mask some", POSIX_SPAWN_SETSIGMASK, &some, 0, search);
		sigaction(SIGUSR1, &ig, 0); sigaction(SIGUSR2, &h, 0); sigaction(64, &ig, 0); sigprocmask(SIG_SETMASK, &some, 0);
		spawn("ignored", 0, 0, &full, search); spawn("default full", POSIX_SPAWN_SETSIGDEF, 0, &full, search); spawn("default some", POSIX_SPAWN_SETSIGDEF, 0, &some, search); spawn("both", POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK, &full, &some, search);
		ig.sa_handler = SIG_DFL; sigaction(SIGUSR1, &ig, 0); sigaction(SIGUSR2, &ig, 0); sigaction(64, &ig, 0); ig.sa_handler = SIG_IGN; sigprocmask(SIG_SETMASK, &none, 0);
	}
	inherit("start handler", ~0ull); inherit("start thread", ~0ull); inherit("start handler thread", ~0ull); inherit("start handler thread", 3ull << 31); inherit("start thread", 7ull << 31); inherit("start handler", 1ull << 33); inherit("start ids", ~0ull); inherit("start main", ~0ull); inherit("start handler ids", ~0ull); inherit("start handler main", ~0ull);
	return 0;
}

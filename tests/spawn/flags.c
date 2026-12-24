/* Attribute flags, the caller's errno and shared state around posix_spawn.
 * The same object must print the same lines with every library. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

extern char **environ;

static void handler(int s)
{
	(void)s;
}

static int prepared, copied;

static void before(void)
{
	prepared++;
}

static void after(void)
{
	copied++;
}

static int descriptors(void)
{
	int n = 0;
	for (int i = 0; i < 64; i++)
		n += fcntl(i, F_GETFD) >= 0;
	return n;
}

static void show(const char *name, int r, pid_t pid)
{
	int status = -1, e = errno;
	if (!r && waitpid(pid, &status, 0) != pid)
		status = -2;
	printf("%s: result %d errno %d pid %s status %x\n", name, r, e,
	       pid == 54321 ? "kept" : "set", status);
}

static int child(char **argv)
{
	struct sigaction sa;
	sigset_t mask;
	int bits = 0;
	if (!strcmp(argv[1], "ids"))
		return getuid() != geteuid() || getgid() != getegid();
	sigaction(SIGUSR1, 0, &sa);
	bits |= sa.sa_handler == SIG_DFL;
	sigaction(SIGUSR2, 0, &sa);
	bits |= (sa.sa_handler == SIG_IGN) << 1;
	sigprocmask(SIG_SETMASK, 0, &mask);
	bits |= sigismember(&mask, SIGHUP) << 2;
	bits |= (getpgrp() == getpid()) << 3;
	bits |= (getsid(0) == getpid()) << 4;
	bits |= (descriptors() == 3) << 5;
	return bits;
}

int main(int argc, char **argv)
{
	static const short flags[] = {
		0, POSIX_SPAWN_RESETIDS, POSIX_SPAWN_SETPGROUP,
		POSIX_SPAWN_SETSCHEDPARAM, POSIX_SPAWN_SETSCHEDULER,
		POSIX_SPAWN_USEVFORK, POSIX_SPAWN_SETSID,
		POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF, 0xff
	};
	posix_spawnattr_t attr;
	posix_spawn_file_actions_t actions;
	char *args[] = { argv[0], "state", 0 };
	char *ids[] = { argv[0], "ids", 0 };
	struct sigaction sa = { .sa_handler = handler };
	sigset_t hup, usr2;
	pid_t pid;
	int r;

	if (argc > 1)
		return child(argv);
	setvbuf(stdout, 0, _IOLBF, 0);
	for (int i = 3; i < 64; i++)
		close(i);
	sigaction(SIGUSR1, &sa, 0);
	signal(SIGUSR2, SIG_IGN);
	sigemptyset(&hup);
	sigaddset(&hup, SIGHUP);
	sigemptyset(&usr2);
	sigaddset(&usr2, SIGUSR2);
	pthread_atfork(before, after, after);
	posix_spawnattr_init(&attr);
	for (size_t i = 0; i < sizeof flags / sizeof *flags; i++) {
		char name[32];
		posix_spawnattr_setsigmask(&attr, &hup);
		posix_spawnattr_setsigdefault(&attr, &usr2);
		snprintf(name, sizeof name, "flags %02x", flags[i]);
		printf("set %d\n", posix_spawnattr_setflags(&attr, flags[i]));
		errno = 77;
		pid = 54321;
		/* A new session cannot also join another process group. */
		r = posix_spawn(&pid, argv[0], 0, &attr, args, environ);
		show(name, r, pid);
	}
	posix_spawnattr_setflags(&attr, POSIX_SPAWN_RESETIDS);
	errno = 77;
	r = posix_spawnp(&pid, argv[0], 0, &attr, ids, environ);
	show("ids", r, pid);

	/* The handler of the parent survives, and so does its mask. */
	sigaction(SIGUSR1, 0, &sa);
	sigprocmask(SIG_SETMASK, 0, &hup);
	printf("parent: handler %d mask %d descriptors %d\n",
	       sa.sa_handler == handler, sigismember(&hup, SIGHUP), descriptors());

	errno = 77;
	pid = 54321;
	r = posix_spawn(&pid, "./missing", 0, 0, args, environ);
	show("missing", r, pid);
	errno = 77;
	r = posix_spawnp(&pid, "velc-missing-program", 0, 0, args, environ);
	show("missing in PATH", r, pid);
	errno = 77;
	r = posix_spawnp(&pid, "", 0, 0, args, environ);
	show("empty", r, pid);
	errno = 77;
	r = posix_spawn(&pid, "/", 0, 0, args, environ);
	show("directory", r, pid);
	setenv("PATH", "/velc-missing::", 1);
	errno = 77;
	r = posix_spawnp(&pid, strrchr(argv[0], '/') + 1, 0, 0, args, environ);
	show("second entry of PATH", r, pid);

	posix_spawn_file_actions_init(&actions);
	posix_spawn_file_actions_adddup2(&actions, 40, 41);
	errno = 77;
	pid = 54321;
	r = posix_spawn(&pid, argv[0], &actions, 0, args, environ);
	show("bad dup2", r, pid);
	posix_spawn_file_actions_destroy(&actions);
	posix_spawn_file_actions_init(&actions);
	posix_spawn_file_actions_addopen(&actions, 5, "./missing", O_RDONLY, 0);
	errno = 77;
	r = posix_spawn(&pid, argv[0], &actions, 0, args, environ);
	show("bad open", r, pid);
	posix_spawn_file_actions_destroy(&actions);
	posix_spawn_file_actions_init(&actions);
	posix_spawn_file_actions_addchdir_np(&actions, "./missing");
	errno = 77;
	r = posix_spawn(&pid, argv[0], &actions, 0, args, environ);
	show("bad chdir", r, pid);
	posix_spawn_file_actions_destroy(&actions);
	printf("atfork %d %d, descriptors %d, children %d\n", prepared, copied,
	       descriptors(), waitpid(-1, &r, WNOHANG));
	return 0;
}

/* Credential changes must reach every thread. Runs as root (sudo) in private
   namespaces; only the test's own processes change credentials. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <grp.h>
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <sys/syscall.h>
#include <dirent.h>

enum { N = 12 };
static volatile int stop;
static volatile unsigned long spins;
static sem_t never;
static void *worker(void *p)
{
	sigset_t all; sigfillset(&all);
	switch ((long)p % 5) {
	case 0: while (!stop) spins++; break;
	case 1: while (!stop) { struct timespec t = {0, 1000000}; nanosleep(&t, 0); } break;
	case 2: { int r; while ((r = sem_wait(&never)) && errno == EINTR) printf("EINTR seen\n"); break; }
	case 3: pthread_sigmask(SIG_BLOCK, &all, 0); while (!stop) usleep(1000); break;
	case 4: while (!stop) sched_yield(); break;
	}
	return p;
}
static void *churn(void *p)
{
	while (!stop) { pthread_t t; if (!pthread_create(&t, 0, (void *(*)(void *))strlen, "x")) pthread_join(t, 0); }
	return p;
}
/* One line that is the same for all tasks, or a complaint. */
static void tasks(const char *label)
{
	DIR *d = opendir("/proc/self/task"); struct dirent *e; char first[300] = ""; int same = 1;
	while ((e = readdir(d))) {
		if (e->d_name[0] == '.') continue;
		char path[300], line[256], all[300] = ""; snprintf(path, sizeof path, "/proc/self/task/%s/status", e->d_name);
		FILE *f = fopen(path, "r"); if (!f) continue;
		while (fgets(line, sizeof line, f)) if (!strncmp(line, "Uid:", 4) || !strncmp(line, "Gid:", 4) || !strncmp(line, "Groups:", 7)) { line[strcspn(line, "\n")] = 0; strncat(all, line, 299 - strlen(all)); }
		fclose(f); if (!*all) continue;
		if (!*first) strcpy(first, all); else if (strcmp(first, all)) same = 0;
	}
	closedir(d);
	for (char *s = first; *s; s++) if (*s == '\t') *s = ' ';
	printf("%s same %d {%s}\n", label, same, first);
}
#define C(e) do { R(#e, e); tasks(#e); } while (0)
/* All threads are joined. pthread_join waits until the kernel has let go of the memory of the thread; the task itself,
   which runs no more code and has the ids of its last call, leaves /proc a moment later. One that stays is an error. */
static void alone(void)
{
	int left = 0;
	for (int i = 0; i < 5000; i++) {
		DIR *d = opendir("/proc/self/task"); struct dirent *e; left = -1;
		while ((e = readdir(d))) left += e->d_name[0] != '.';
		closedir(d); if (!left) return;
		usleep(1000);
	}
	printf("%d joined threads stay\n", left);
}
static void calls(void)
{
	gid_t many[3] = {5, 6, 7};
	C(setgroups(3, many)); C(initgroups("nosuchuser", 42)); C(initgroups("root", 0));
	C(setregid(-1, 100)); C(setregid(200, -1)); C(setresgid(1, 2, 3)); C(setresgid(-1, -1, -1)); C(setegid(3)); C(setgid(50));
	C(setreuid(-1, 0)); C(seteuid(1000)); C(setegid(7777)); C(seteuid(0)); C(setresuid(10, 0, 30)); C(setreuid(30, -1)); C(seteuid(30)); C(setuid(0)); C(setuid(12345)); C(setresuid(30, 30, 30));
	C(setreuid(0, 0)); C(setresuid(0, -1, -1)); C(setgid(0)); C(seteuid(-1)); C(setegid(-1)); C(setgroups(0, 0)); C(initgroups("root", 0));
	C(setuid(30));
}
static void in_child(const char *label, void (*body)(void))
{
	fflush(stdout); pid_t pid = fork();
	if (!pid) { printf("== %s\n", label); body(); fflush(stdout); _exit(0); }
	int s; waitpid(pid, &s, 0); printf("%s status %x\n", label, s);
}
static pthread_t t[N + 1];
static void start(void) { stop = 0; for (long i = 0; i < N; i++) pthread_create(t + i, 0, worker, (void *)i); usleep(20000); }
static void finish(void) { stop = 1; for (int i = 0; i < N; i++) { sem_post(&never); } for (int i = 0; i < N; i++) pthread_join(t[i], 0); }
static void threaded(void) { start(); calls(); finish(); }
/* Threads are created and destroyed during the changes. */
static void churning(void)
{
	pthread_t c[2]; stop = 0; for (int i = 0; i < 2; i++) pthread_create(c + i, 0, churn, 0);
	int bad = 0; for (int i = 0; i < 100; i++) { if (setresuid(-1, i & 1 ? 0 : 1000, 0)) bad++; if (geteuid() != (i & 1 ? 0 : 1000)) bad++; }
	stop = 1; for (int i = 0; i < 2; i++) pthread_join(c[i], 0);
	printf("bad %d\n", bad); alone(); tasks("after churn");
}
static int results[2];
static void *racer(void *p) { long me = (long)p; for (int i = 0; i < 100; i++) if (setegid(100 + me)) results[me]++; return 0; }
static void racing(void)
{
	pthread_t a, b; pthread_create(&a, 0, racer, (void *)0); pthread_create(&b, 0, racer, (void *)1); pthread_join(a, 0); pthread_join(b, 0);
	printf("failures %d %d group ok %d\n", results[0], results[1], getegid() == 100 || getegid() == 101); setegid(100); alone(); tasks("race"); }
/* Fork from a thread while others change credentials. */
static void forking(void)
{
	pthread_t a; results[1] = 0; pthread_create(&a, 0, racer, (void *)1); int bad = 0;
	for (int i = 0; i < 40; i++) { pid_t p = fork(); if (!p) { alarm(5); _exit(setegid(5) || getegid() != 5); } int s; waitpid(p, &s, 0); bad += s != 0; }
	pthread_join(a, 0); printf("bad children %d failures %d\n", bad, results[1]);
}
/* Limits: a set*id that fails with RLIMIT or privilege leaves all threads. */
static void unprivileged(void) { start(); C(setgroups(0, 0)); C(setresgid(9, 9, 9)); C(setresuid(9, 9, 9)); C(setgroups(0, 0)); C(setresgid(8, 8, 8)); C(setregid(8, 9)); C(setreuid(9, 8)); C(seteuid(8)); C(setegid(8)); C(initgroups("root", 0)); finish(); }
/* A child of vfork shares the memory, so also the list of the threads, which are not its own. */
static void sharing(void)
{
	start();
	for (int i = 0; i < 3; i++) {
		pid_t p = vfork();
		if (!p) _exit(setgid(77 + i) ? 1 : (int)getegid() != 77 + i ? 2 : setuid(1000) ? 3 : geteuid() != 1000 ? 4 : 0);
		int s; waitpid(p, &s, 0); printf("vfork status %x\n", s); tasks("after vfork");
	}
	C(setgid(5)); finish();
}

int main(void)
{
	sem_init(&never, 0, 0);
	in_child("single", calls); in_child("threaded", threaded); in_child("churn", churning); in_child("racing", racing); in_child("forking", forking); in_child("sharing", sharing); in_child("unprivileged", unprivileged);
	tasks("parent");
}

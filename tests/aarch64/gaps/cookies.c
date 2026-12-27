/* The stream that getmntent reads is one of the program, and its read function
   forks or calls getmntent for another stream. In the child the call goes on with
   the bytes of the line that it has already. */
#include "gaps.h"
#include <mntent.h>

struct source { const char *parts[4]; int next, act, forked, status; };
enum { NOTHING, FORK, OTHER };

static void show(const char *who, FILE *f)
{
	struct mntent *m = getmntent(f);
	if (m) printf("%s: %s %s %s %s %d %d\n", who, m->mnt_fsname, m->mnt_dir, m->mnt_type, m->mnt_opts, m->mnt_freq, m->mnt_passno);
	else printf("%s: none\n", who);
	fflush(stdout);
}

/* One part for each call. Before part `act >> 4` it does what `act & 15` says. */
static ssize_t part(void *cookie, char *to, size_t n)
{
	struct source *s = cookie;
	if (s->next == s->act >> 4) {
		if ((s->act & 15) == FORK) {
			/* The child reads to the end first. */
			pid_t pid = fork();
			if (pid > 0) { s->forked = 1; waitpid(pid, &s->status, 0); }
			else if (pid) printf("no fork\n");
		}
		if ((s->act & 15) == OTHER) {
			static char text[] = "inner /i t o 5 6\n";
			FILE *f = fmemopen(text, strlen(text), "r");
			show("inside", f); fclose(f);
		}
	}
	const char *p = s->next < 4 ? s->parts[s->next] : 0;
	if (!p) return 0;
	s->next++;
	size_t have = strlen(p);
	if (have > n) have = n;
	memcpy(to, p, have);
	return have;
}

/* Its own process, so that a call which does not end is one record. */
static void one(const char *who, int act)
{
	int st;
	fflush(stdout);
	pid_t pid = fork();
	if (!pid) {
		struct source s = {{"half", "line /m t o,", "p 1 2\n", "next /n t o 3 4\n"}, 0, act, 0, 0};
		alarm(10);
		FILE *f = fopencookie(&s, "r", (cookie_io_functions_t){.read = part});
		show(who, f); show(who, f); show(who, f);
		if (s.forked) printf("%s: child exit %d signal %d\n", who, WEXITSTATUS(s.status), WTERMSIG(s.status));
		fclose(f); fflush(stdout); _exit(0);
	}
	waitpid(pid, &st, 0);
	printf("%s: exit %d signal %d\n", who, WEXITSTATUS(st), WTERMSIG(st));
}

int main(void)
{
	one("plain", NOTHING);
	one("other first", 0 << 4 | OTHER);
	one("fork first", 0 << 4 | FORK);
	one("fork second", 1 << 4 | FORK);
	one("fork third", 2 << 4 | FORK);
	one("fork next line", 3 << 4 | FORK);
	return 0;
}

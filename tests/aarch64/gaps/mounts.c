/* A child after fork calls getmntent while another thread of the parent is in
   it. The line of getmntent belongs to getline, which that thread may have
   stopped after its realloc released the old line and before it wrote the new
   address down. The allocator of this program stops it exactly there, and no
   block that was released can be used again: a child that takes the old line
   ends with SIGSEGV. musl does that, so run.py has the answer. */
#include "gaps.h"
#include <mntent.h>
#include <pthread.h>
#include <semaphore.h>
#include <sys/ioctl.h>
#include <sys/mman.h>

enum { PAGE = 65536, HEAD = 64 };
static __thread int grows;
static sem_t inside, go;

/* The size is in the page before the block. */
void *malloc(size_t n)
{
	size_t size = (n + 2 * PAGE - 1) / PAGE * PAGE;
	char *p = n > 1 << 30 ? MAP_FAILED : mmap(0, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	if (p == MAP_FAILED) { errno = ENOMEM; return 0; }
	*(size_t *)p = n;
	return p + HEAD;
}
void free(void *p)
{
	if (!p) return;
	size_t *start = (size_t *)((char *)p - HEAD);
	mprotect(start, (*start + 2 * PAGE - 1) / PAGE * PAGE, PROT_NONE);
}
void *calloc(size_t a, size_t b) { return b && a > (1 << 30) / b ? (errno = ENOMEM, (void *)0) : malloc(a * b); }
void *aligned_alloc(size_t a, size_t n) { return a <= HEAD ? malloc(n) : (errno = ENOMEM, (void *)0); }
void *realloc(void *p, size_t n)
{
	char *q = malloc(n);
	if (!q || !p) return q;
	size_t old = *(size_t *)((char *)p - HEAD);
	memcpy(q, p, old < n ? old : n);
	free(p);
	if (grows) { grows = 0; sem_post(&inside); sem_wait(&go); }
	return q;
}

static void show(const char *who, FILE *f)
{
	struct mntent *m = getmntent(f);
	if (m) printf("%s: %.12s %.12s %s %s %d %d\n", who, m->mnt_fsname, m->mnt_dir, m->mnt_type, m->mnt_opts, m->mnt_freq, m->mnt_passno);
	else printf("%s: none\n", who);
	fflush(stdout);
}

/* Fork, and let the child read from its own stream. */
static void child(const char *who, FILE *f)
{
	int st;
	pid_t pid = fork();
	if (!pid) { alarm(10); show(who, f); show(who, f); _exit(0); }
	waitpid(pid, &st, 0);
	printf("%s: exit %d signal %d\n", who, WEXITSTATUS(st), WTERMSIG(st)); fflush(stdout);
}

static void *grow(void *f) { grows = 1; show("grown", f); return 0; }
static void *wait_for_text(void *f) { show("late", f); return 0; }

int main(void)
{
	static char text[9000] = "first /1 t o 1 2\n";
	static char lines[] = "a /a t o 5 6\nb\\040c /b t o 7 8\nd /d t o 9 1\ne /e t o 2 3\n";
	int ends[2];
	pthread_t t;
	alarm(60); sem_init(&inside, 0, 0); sem_init(&go, 0, 0);
	size_t n = strlen(text);
	memset(text + n, 'x', 6000); strcpy(text + n + 6000, " /2 t o 3 4\n");
	FILE *f = fmemopen(text, strlen(text), "r");
	FILE *own = fmemopen(lines, strlen(lines), "r");
	show("alone", f);
	child("idle", own);

	/* The thread has released the line. */
	pthread_create(&t, 0, grow, f); sem_wait(&inside);
	child("released", own);
	sem_post(&go); pthread_join(t, 0);

	/* The thread waits for the rest of its line. */
	pipe(ends); FILE *late = fdopen(ends[0], "r");
	write(ends[1], "half", 4); pthread_create(&t, 0, wait_for_text, late);
	for (int left = 1; left;) { usleep(1000); ioctl(ends[0], 0x541b, &left); }
	child("waiting", own);
	write(ends[1], " /h t o 1 1\n", 12); pthread_join(t, 0);
	show("after", own);
	return 0;
}

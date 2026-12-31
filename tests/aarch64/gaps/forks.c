/* fork while other threads keep the library's locks busy. The child must be
   able to use every one of these functions, and so must the parent. Streams
   that another thread has locked stay locked in the child, so nothing here
   shares a stream or flushes all of them. */
#include "gaps.h"
#include <aio.h>
#include <dirent.h>
#include <libintl.h>
#include <locale.h>
#include <mntent.h>
#include <pthread.h>
#include <semaphore.h>
#include <sys/mman.h>
#include <syslog.h>
#include <time.h>
#include <unistd.h>

static volatile int stop; static char dir[] = "/tmp/gapXXXXXX", path[64];
static void zone(void) { struct tm t; time_t n = 86400 * 200; setenv("TZ", "", 0); localtime_r(&n, &t); tzset(); mktime(&t); }
static void text(void) { static int k; bindtextdomain("gapdomain", k++ & 1 ? "/tmp" : "/usr"); dgettext("gapdomain", "message"); }
static void streams(void) { FILE *f = fopen("/dev/null", "w"); if (f) { fputs("text", f); fflush(f); fclose(f); } }
static void numbers(void) { srandom(random()); random(); }
static void semaphores(void) { char n[32]; snprintf(n, 32, "/gapsem%d", getpid()); sem_t *s = sem_open(n, O_CREAT, 0600, 1); if (s != SEM_FAILED) { sem_wait(s); sem_post(s); sem_close(s); } }
static void none(void) {}
static void handlers(void) { static int n; if (__atomic_add_fetch(&n, 1, __ATOMIC_RELAXED) < 60000) { atexit(none); } }
static void logs(void) { openlog("gap", LOG_NDELAY, LOG_USER); syslog(LOG_INFO, "entry"); closelog(); }
static void memory(void) { void *p[16]; for (int i = 0; i < 16; i++) p[i] = malloc(40 << (i % 9)); for (int i = 0; i < 16; i++) free(p[i]); }
static void keys(void) { pthread_key_t k; if (!pthread_key_create(&k, 0)) { pthread_setspecific(k, "x"); pthread_key_delete(k); } }
static void locales(void) { setlocale(LC_CTYPE, "C.UTF-8"); setlocale(LC_ALL, 0); locale_t l = newlocale(LC_ALL_MASK, "C.UTF-8", 0); if (l) freelocale(l); }
static void *empty(void *p) { return p; }
static void threads(void) { pthread_t t; if (!pthread_create(&t, 0, empty, 0)) pthread_join(t, 0); }
static void mounts(void) { FILE *f = setmntent("/dev/null", "r"); if (f) { struct mntent m; char b[100]; getmntent_r(f, &m, b, 100); endmntent(f); } }
static void requests(void) { char b[4]; int fd = open("/dev/null", O_RDONLY); struct aiocb a = {.aio_fildes = fd, .aio_buf = b, .aio_nbytes = 4}; if (!aio_read(&a)) { const struct aiocb *l[] = {&a}; while (aio_error(&a) == EINPROGRESS) aio_suspend(l, 1, 0); } close(fd); }
static void prepare(void) { pthread_atfork(0, 0, 0); }
static void (*const list[])(void) = {zone, text, streams, numbers, semaphores, handlers, logs, memory, keys, locales, threads, mounts, requests};
static const char *const names[] = {"zone", "text", "streams", "numbers", "semaphores", "handlers", "logs", "memory", "keys", "locales", "threads", "mounts", "requests", "clear", "start"};
#define N (sizeof list / sizeof *list)

static void *hammer(void *p) { while (!stop) list[(size_t)p](); return 0; }
static void clear(void) { char n[32]; snprintf(n, 32, "/gapsem%d", getpid()); sem_unlink(n); }

int main(void)
{
	int *at = mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0), lost[N + 2] = {0};
	int null = open("/dev/null", O_WRONLY); dup2(null, 2);
	alarm(100); prepare();
	/* One subject at a time, so that its lock is held for much of the time. */
	for (size_t k = 0; k <= N; k++) {
		pthread_t t[N]; int count = 0, bad = 0, hung = 0; stop = 0;
		if (k < N) while (count < 2) pthread_create(t + count++, 0, hammer, (void *)k);
		else for (; count < (int)N; count++) pthread_create(t + count, 0, hammer, (void *)(size_t)count);
		struct timespec a, b; clock_gettime(CLOCK_MONOTONIC, &a); int rounds = 0;
		for (; rounds < (k < N ? 300 : 600); rounds++) {
			clock_gettime(CLOCK_MONOTONIC, &b); if (b.tv_sec - a.tv_sec > (k < N ? 2 : 8) && rounds > 5) break;
			*at = N + 1; pid_t pid = fork();
			if (!pid) {
				signal(SIGALRM, SIG_DFL); alarm(3);
				if (k < N) { *at = k; for (int i = 0; i < 3; i++) list[k](); }
				else for (size_t i = 0; i < N; i++) { *at = i; list[i](); }
				*at = N; clear(); _exit(0);
			}
			/* These lines come with a failure only, before the summary that counts it. */
			if (pid < 0) { bad++; printf("fork: errno %d\n", errno); continue; }
			int st; if (waitpid(pid, &st, 0) != pid) { bad++; printf("waitpid: errno %d\n", errno); continue; }
			if (WIFSIGNALED(st) && WTERMSIG(st) == SIGALRM) { if (k == N) lost[*at]++; if (++hung > 2) break; } else if (st) { bad++; printf("child: signal %d exit %d in %s\n", WTERMSIG(st), WEXITSTATUS(st), names[*at]); }
			if (k == N) for (size_t i = 0; i < N; i++) list[i]();
		}
		stop = 1; for (int i = 0; i < count; i++) pthread_join(t[i], 0);
		printf("%s: hung %d failed %d enough %d\n", k < N ? names[k] : "all", hung, bad, rounds > 5 || hung > 2); fflush(stdout);
	}
	for (size_t i = 0; i < N + 2; i++) if (lost[i]) printf("hung in %s\n", names[i]);
	clear();
	return 0;
}

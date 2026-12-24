/* Which functions act on a cancellation request, what they report when it is
   masked, and whether descriptors are left open. Requests are not started with
   cancellation pending: musl then leaves the frame its new thread reads. The resolver has its own
   cases in addrinfo.c. Runs in a private namespace with an empty /etc. */
#include "gaps.h"
#include <aio.h>
#include <dirent.h>
#include <ifaddrs.h>
#include <mqueue.h>
#include <net/if.h>
#include <poll.h>
#include <pthread.h>
#include <pwd.h>
#include <shadow.h>
#include <sys/socket.h>
#include <termios.h>
#include <wordexp.h>

static int descriptors(void)
{
	DIR *d = opendir("/proc/self/fd"); int n = 0;
	while (readdir(d)) n++;
	closedir(d);
	return n;
}
static long code; static int reached, cleaned; static int sv[2], file; static mqd_t queue;
static struct aiocb slow, done; static char room[64];
static const struct aiocb *const both[] = {&slow, 0, &done}, *const idle[] = {&slow}, *const finished[] = {&slow, &done};

static void suspend(void) { code = aio_suspend(idle, 1, 0); }
static void suspend_two(void) { code = aio_suspend(both, 3, &(struct timespec){0, 30000000}); }
static void suspend_time(void) { code = aio_suspend(idle, 1, &(struct timespec){0, 30000000}); }
static void suspend_done(void) { code = aio_suspend(finished, 2, 0); }
static void suspend_none(void) { code = aio_suspend(0, 0, &(struct timespec){0, 1000}); }
static void suspend_bad(void) { code = aio_suspend(idle, -1, 0); }
static void list_slow(void) { static struct aiocb all[2]; static int n; static char b[4]; struct aiocb *a = all + n++; *a = (struct aiocb){.aio_fildes = sv[0], .aio_buf = b, .aio_nbytes = 4, .aio_lio_opcode = LIO_READ}; struct aiocb *l[] = {a}; code = lio_listio(LIO_WAIT, l, 1, 0); }
static void list_nowait(void) { code = lio_listio(LIO_NOWAIT, 0, 0, 0); }
static void cancel_all(void) { code = aio_cancel(file, 0); }
static void interfaces(void) { struct ifaddrs *a; code = getifaddrs(&a); if (!code) freeifaddrs(a); }
static void indices(void) { struct if_nameindex *n = if_nameindex(); code = n ? 0 : -1; if (n) if_freenameindex(n); }
static void shadow(void) { struct spwd s, *r; char b[1100]; code = getspnam_r("user", &s, b, sizeof b, &r); if (code) { errno = code; code = -1; } }
static void shadow_dir(void) { struct spwd s, *r; char b[1100]; code = getspnam_r("tcb", &s, b, sizeof b, &r); if (code) { errno = code; code = -1; } }
static void shadow_static(void) { code = getspnam("user") ? 0 : -1; }
static void shadow_file(void) { FILE *f = fopen("/etc/shadow", "r"); code = fgetspent(f) ? 0 : -1; fclose(f); }
static void password(void) { code = getpass("ask") ? 0 : -1; }
static void lock(void) { code = lckpwdf(); ulckpwdf(); }
static void notify(void) { struct sigevent e = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1}; code = mq_notify(queue, &e); mq_notify(queue, 0); }
static void words(void) { wordexp_t w; code = wordexp("$(echo a) b", &w, 0); if (!code) wordfree(&w); }
static void words_plain(void) { wordexp_t w; code = wordexp("a b", &w, 0); if (!code) wordfree(&w); }
static void close_it(void) { code = close(open("/dev/null", O_RDONLY)); }
static void wide_id(void) { code = seteuid(geteuid()); }
static void temporary(void) { char b[L_tmpnam]; code = tmpnam(b) ? 0 : -1; }

struct job { void (*run)(void); int state; };
static void clean(void *p) { cleaned++; }
static void *body(void *p)
{
	struct job *j = p;
	pthread_cleanup_push(clean, 0);
	pthread_setcancelstate(j->state, 0); pthread_cancel(pthread_self());
	errno = 0; j->run(); int e = errno;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	reached = 1; printf("  result %ld errno %d\n", code, code < 0 ? e : 0);
	pthread_cleanup_pop(0);
	return 0;
}
static void *waiting(void *p) { pthread_cleanup_push(clean, 0); ((struct job *)p)->run(); reached = 1; pthread_cleanup_pop(0); return 0; }

int main(void)
{
	alarm(20); setvbuf(stdout, 0, _IOLBF, 0);
	put("/etc/passwd", "user:x:1:5::/:\n"); put("/etc/shadow", "root::1:2:3:4:5:6:7\nuser:hash:1:2:3:4:5:6:7\n");
	mkdir("/etc/tcb", 0700); mkdir("/etc/tcb/tcb", 0700); put("/etc/tcb/tcb/shadow", "tcb:hash:1:2:3:4:5:6:7\n");
	setsid(); setpgid(0, 0);
	file = open("/etc/passwd", O_RDONLY); socketpair(AF_UNIX, SOCK_STREAM, 0, sv);
	queue = mq_open("/gapcancel", O_CREAT | O_RDWR, 0600, 0); printf("queue %d\n", queue >= 0);
	done = (struct aiocb){.aio_fildes = file, .aio_buf = room, .aio_nbytes = 4}; aio_read(&done); while (aio_error(&done) == EINPROGRESS) usleep(100);
	slow = (struct aiocb){.aio_fildes = sv[0], .aio_buf = room + 32, .aio_nbytes = 4}; aio_read(&slow);
	static const struct { const char *name; void (*run)(void); } list[] = {
#define P(f) {#f, f}
		P(suspend_two), P(suspend_time), P(suspend_done), P(suspend_none), P(suspend_bad), P(list_nowait), P(cancel_all),
		P(interfaces), P(indices), P(shadow), P(shadow_dir), P(shadow_static), P(shadow_file), P(password), P(lock), P(notify), P(words), P(words_plain), P(close_it), P(wide_id), P(temporary)};
	for (unsigned i = 0; i < 2 * sizeof list / sizeof *list; i++) {
		struct job j = {list[i / 2].run, i & 1 ? PTHREAD_CANCEL_MASKED : PTHREAD_CANCEL_ENABLE}; pthread_t t; void *r; int before = descriptors();
		reached = cleaned = 0; pthread_create(&t, 0, body, &j); pthread_join(t, &r);
		printf("pending %s%s: canceled %d reached %d cleaned %d leaked %d\n", list[i / 2].name, i & 1 ? " masked" : "", r == PTHREAD_CANCELED, reached, cleaned, descriptors() - before); fflush(stdout);
	}
	/* Cancelled while blocked. */
	void (*blocked[])(void) = {suspend, list_slow};
	for (int i = 0; i < 2; i++) {
		struct job j = {blocked[i], 0}; pthread_t t; void *r; int before = descriptors();
		reached = cleaned = 0; pthread_create(&t, 0, waiting, &j); usleep(50000); pthread_cancel(t); pthread_join(t, &r);
		printf("waiting %d: canceled %d reached %d cleaned %d leaked %d\n", i, r == PTHREAD_CANCELED, reached, cleaned, descriptors() - before);
	}
	/* The requests are still running and can still finish. */
	printf("slow %d\n", aio_error(&slow)); write(sv[1], "1234567890123456", 16);
	for (int i = 0; i < 1000 && aio_error(&slow) == EINPROGRESS; i++) usleep(1000);
	printf("slow %d %zd\n", aio_error(&slow), aio_return(&slow));
	mq_unlink("/gapcancel");
	return 0;
}

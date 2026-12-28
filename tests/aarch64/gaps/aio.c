#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <aio.h>
#include <limits.h>
#include <pthread.h>
#include <semaphore.h>
#include <time.h>
#include <sys/socket.h>

static int wait_for(struct aiocb *cb) { const struct aiocb *l[1] = {cb}; while (aio_error(cb) == EINPROGRESS) aio_suspend(l, 1, 0); return aio_error(cb); }
#define DONE(label, cb) do { int e_ = wait_for(cb); printf("%s error %d return %zd\n", label, e_, aio_return(cb)); } while (0)
static sem_t sem; static volatile int value, code, signalled, from; static pthread_attr_t *unused;
static void notify(union sigval v) { value = v.sival_int; sem_post(&sem); }
static void handler(int s, siginfo_t *i, void *c) { (void)c; signalled = s; value = i->si_value.sival_int; code = i->si_code; from = i->si_pid == getpid(); }
static void nothing(int s) { (void)s; }
static int fdx; static struct aiocb slow;
static void *poker(void *p) { usleep(50000); pthread_kill(*(pthread_t *)p, SIGUSR2); return 0; }
static void *feeder(void *p) { (void)p; usleep(50000); return (void *)write(fdx, "late", 4); }

int main(void)
{
	(void)unused; char path[] = "/tmp/aioXXXXXX", buf[8][64]; int fd = mkstemp(path); unlink(path); sem_init(&sem, 0, 0);
	struct aiocb w = {.aio_fildes = fd, .aio_buf = "hello world", .aio_nbytes = 11, .aio_offset = 3, .aio_sigevent.sigev_notify = SIGEV_NONE};
	R("write", aio_write(&w)); DONE("write", &w); R("position", lseek(fd, 0, SEEK_CUR));
	struct aiocb r = {.aio_fildes = fd, .aio_buf = buf[0], .aio_nbytes = 64, .aio_offset = 3, .aio_sigevent.sigev_notify = SIGEV_NONE};
	memset(buf, 0, sizeof buf); R("read", aio_read(&r)); DONE("read", &r); printf("data [%s]\n", buf[0]);
	r.aio_offset = -1; R("read negative", aio_read(&r)); DONE("read negative", &r); r.aio_offset = 100; aio_read(&r); DONE("read end", &r);
	r.aio_fildes = -1; R("read badfd", aio_read(&r)); printf("badfd error %d\n", aio_error(&r)); w.aio_fildes = 1000; R("write closed", aio_write(&w)); printf("closed error %d\n", aio_error(&w));
	int ro = open("/dev/null", O_RDONLY); w.aio_fildes = ro; R("write ro", aio_write(&w)); DONE("write ro", &w);
	/* Appends keep their order. The file must not get the number of the one that was closed: musl can
	   take it for that one then (M104, tests/musl-bugs). */
	int ap = open("/tmp", O_TMPFILE | O_RDWR | O_APPEND, 0600); close(ro); struct aiocb a[64]; char digit[64]; memset(a, 0, sizeof a);
	for (int i = 0; i < 64; i++) { digit[i] = '0' + i; a[i].aio_fildes = ap; a[i].aio_buf = digit + i; a[i].aio_nbytes = 1; a[i].aio_sigevent.sigev_notify = SIGEV_NONE; if (aio_write(a + i)) printf("append %d failed %d\n", i, errno); }
	struct aiocb sy = {.aio_fildes = ap, .aio_sigevent.sigev_notify = SIGEV_NONE}; R("fsync", aio_fsync(O_SYNC, &sy)); DONE("fsync", &sy);
	int left = 0; for (int i = 0; i < 64; i++) left += aio_error(a + i) == EINPROGRESS; printf("pending after fsync %d\n", left); for (int i = 0; i < 64; i++) if (wait_for(a + i) || aio_return(a + i) != 1) printf("append result %d\n", i);
	char back[65] = ""; pread(ap, back, 64, 0); printf("appended %d\n", !memcmp(back, digit, 64)); close(ap);
	sy.aio_fildes = fd; R("fdatasync", aio_fsync(O_DSYNC, &sy)); DONE("fdatasync", &sy); R("fsync op", aio_fsync(0, &sy)); sy.aio_fildes = -1; R("fsync fd", aio_fsync(O_SYNC, &sy)); printf("fsync fd error %d\n", aio_error(&sy));
	/* Notification. */
	struct sigaction sa = {.sa_sigaction = handler, .sa_flags = SA_SIGINFO}; sigaction(SIGUSR1, &sa, 0); sigset_t set, old; sigemptyset(&set); sigaddset(&set, SIGUSR1); sigprocmask(SIG_BLOCK, &set, &old);
	r = (struct aiocb){.aio_fildes = fd, .aio_buf = buf[1], .aio_nbytes = 5, .aio_offset = 3, .aio_sigevent = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1, .sigev_value.sival_int = 77}};
	R("read signal", aio_read(&r)); while (!signalled) sigsuspend(&old); printf("signal %d value %d code %d self %d error %d\n", signalled == SIGUSR1, value, code, from, aio_error(&r)); sigprocmask(SIG_SETMASK, &old, 0); aio_return(&r);
	r.aio_sigevent = (struct sigevent){.sigev_notify = SIGEV_THREAD, .sigev_notify_function = notify, .sigev_value.sival_int = 88}; R("read thread", aio_read(&r)); sem_wait(&sem); printf("thread value %d error %d return %zd\n", value, aio_error(&r), aio_return(&r));
	/* Cancel, close and suspend on a socket that has no data. */
	int sv[2]; socketpair(AF_UNIX, SOCK_STREAM, 0, sv); slow = (struct aiocb){.aio_fildes = sv[0], .aio_buf = buf[2], .aio_nbytes = 4, .aio_sigevent.sigev_notify = SIGEV_NONE};
	R("slow", aio_read(&slow)); usleep(20000); R("in progress", aio_error(&slow)); const struct aiocb *list[3] = {0, &slow, 0}; struct timespec ts = {0, 20000000}, zero = {0, 0};
	R("suspend timeout", aio_suspend(list, 3, &ts)); R("suspend zero", aio_suspend(list, 3, &zero)); R("suspend negative", aio_suspend(list, -1, 0)); R("suspend empty", aio_suspend(list, 0, &ts));
	struct sigaction ig = {.sa_handler = nothing}; sigaction(SIGUSR2, &ig, 0); pthread_t me = pthread_self(), th; pthread_create(&th, 0, poker, &me); R("suspend interrupted", aio_suspend(list, 3, 0)); pthread_join(th, 0);
	R("cancel", aio_cancel(sv[0], &slow)); DONE("canceled", &slow); R("cancel done", aio_cancel(sv[0], &slow)); R("cancel fd none", aio_cancel(sv[0], 0)); R("cancel badfd", aio_cancel(-1, 0)); R("cancel closed", aio_cancel(1000, 0)); R("cancel mismatch", aio_cancel(sv[1], &slow));
	struct aiocb many[4]; for (int i = 0; i < 4; i++) { many[i] = slow; aio_read(many + i); } usleep(20000); R("cancel all", aio_cancel(sv[0], 0)); for (int i = 0; i < 4; i++) DONE("canceled", many + i);
	aio_read(&slow); fdx = sv[1]; pthread_create(&th, 0, feeder, 0); list[0] = &w; list[0] = 0; R("suspend arrival", aio_suspend(list, 3, 0)); pthread_join(th, 0); DONE("arrival", &slow); printf("late %.4s\n", buf[2]);
	aio_read(&slow); usleep(20000); R("close cancels", close(sv[0]));
	/* Without the hook in close the read stays pending; then end it. */
	for (int i = 0; i < 100 && aio_error(&slow) == EINPROGRESS; i++) usleep(1000);
	if (aio_error(&slow) == EINPROGRESS) { printf("close did not cancel\n"); shutdown(sv[1], SHUT_RDWR); }
	DONE("closed", &slow); close(sv[1]);
	/* Lists. */
	struct aiocb l1 = {.aio_fildes = fd, .aio_buf = "AAA", .aio_nbytes = 3, .aio_offset = 0, .aio_lio_opcode = LIO_WRITE, .aio_sigevent.sigev_notify = SIGEV_NONE}, l2 = l1, l3 = l1, l4 = l1; l2.aio_lio_opcode = LIO_READ; l2.aio_buf = buf[3]; l2.aio_offset = 3; l2.aio_nbytes = 5; l3.aio_lio_opcode = LIO_NOP; l4.aio_lio_opcode = 55; l4.aio_fildes = fd;
	struct aiocb *ls[4] = {&l1, 0, &l2, &l3}; R("lio wait", lio_listio(LIO_WAIT, ls, 4, 0)); printf("l1 %d %zd l2 %d %zd %.5s\n", aio_error(&l1), aio_return(&l1), aio_error(&l2), aio_return(&l2), buf[3]);
	l2.aio_fildes = -1; R("lio error", lio_listio(LIO_WAIT, ls, 4, 0)); printf("l1 %d l2 %d\n", wait_for(&l1), aio_error(&l2)); l2.aio_fildes = fd; struct sigevent se = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = notify, .sigev_value.sival_int = 99}; value = 0;
	R("lio nowait thread", lio_listio(LIO_NOWAIT, ls, 4, &se)); sem_wait(&sem); printf("value %d l1 %d l2 %d\n", value, aio_error(&l1), aio_error(&l2)); se = (struct sigevent){.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1, .sigev_value.sival_int = 111}; signalled = value = 0; sigprocmask(SIG_BLOCK, &set, &old);
	R("lio nowait signal", lio_listio(LIO_NOWAIT, ls, 4, &se)); while (!signalled) sigsuspend(&old); printf("value %d code %d\n", value, code); sigprocmask(SIG_SETMASK, &old, 0); R("lio mode", lio_listio(9, ls, 4, 0)); R("lio negative", lio_listio(LIO_WAIT, ls, -1, 0)); R("lio empty", lio_listio(LIO_WAIT, ls, 0, 0)); R("lio nowait null", lio_listio(LIO_NOWAIT, ls, 4, 0)); DONE("l1", &l1); DONE("l2", &l2);
	/* Fork: the child starts without the parent's operations. */
	socketpair(AF_UNIX, SOCK_STREAM, 0, sv); slow.aio_fildes = sv[0]; aio_read(&slow); usleep(20000); fflush(stdout); pid_t pid = fork();
	if (!pid) { alarm(5); struct aiocb c = {.aio_fildes = fd, .aio_buf = buf[4], .aio_nbytes = 5, .aio_offset = 3, .aio_sigevent.sigev_notify = SIGEV_NONE}; int e = aio_read(&c); int x = wait_for(&c); _exit(e || x || aio_return(&c) != 5); }
	int st; waitpid(pid, &st, 0); printf("child %x parent still %d\n", st, aio_error(&slow)); R("cancel after fork", aio_cancel(sv[0], &slow)); DONE("after fork", &slow);
	/* A handler that is gone when the wait looks still interrupts it. */
	fflush(stdout); pid = fork();
	if (!pid) { signal(SIGUSR1, SIG_DFL); signal(SIGUSR2, SIG_DFL); struct sigaction once = {.sa_handler = nothing, .sa_flags = SA_RESETHAND}; sigaction(SIGUSR2, &once, 0); alarm(5);
		int pv[2]; socketpair(AF_UNIX, SOCK_STREAM, 0, pv); struct aiocb c = slow; c.aio_fildes = pv[0]; aio_read(&c); const struct aiocb *one[1] = {&c}; me = pthread_self(); pthread_create(&th, 0, poker, &me);
		int e = aio_suspend(one, 1, 0); _exit(e == -1 && errno == EINTR ? 0 : 1); }
	waitpid(pid, &st, 0); printf("suspend one-shot handler %x\n", st);
	/* Notification kinds that are neither a signal nor a thread do nothing. */
	for (int kind = 3; kind < 7; kind++) { signalled = 0; se = (struct sigevent){.sigev_notify = kind, .sigev_signo = SIGUSR1}; l1.aio_lio_opcode = LIO_WRITE; struct aiocb *lone[1] = {&l1}; R("lio other kind", lio_listio(LIO_NOWAIT, lone, 1, &se)); DONE("other kind", &l1); for (int i = 0; i < 20; i++) usleep(1000); printf("signalled %d\n", signalled); }
	/* Stress. */
	int bad = 0; for (int round = 0; round < 200; round++) { struct aiocb s[8]; static char b[8][16]; memset(s, 0, sizeof s); for (int i = 0; i < 8; i++) { s[i] = (struct aiocb){.aio_fildes = fd, .aio_buf = b[i], .aio_nbytes = 5, .aio_offset = 3, .aio_sigevent.sigev_notify = SIGEV_NONE}; bad += aio_read(s + i) != 0; } if (round & 1) aio_cancel(fd, 0); for (int i = 0; i < 8; i++) { int e = wait_for(s + i); ssize_t n = aio_return(s + i); bad += !(e == 0 && n == 5) && !((round & 1) && e == ECANCELED && n == -1); } }
	printf("stress bad %d\n", bad);
}

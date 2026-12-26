/* Which public functions act on a pending cancellation request. The list has
   every function of musl whose call graph reaches a cancellable system call,
   other than those in cancel.c, and some neighbours that must not act on it.
   Each runs once with the request enabled and once masked. */
#include "gaps.h"
#include <aio.h>
#include <dirent.h>
#include <ftw.h>
#include <fmtmsg.h>
#include <glob.h>
#include <grp.h>
#include <mqueue.h>
#include <poll.h>
#include <pthread.h>
#include <pty.h>
#include <pwd.h>
#include <resolv.h>
#include <sched.h>
#include <semaphore.h>
#include <spawn.h>
#include <stropts.h>
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/ipc.h>
#include <sys/mman.h>
#include <sys/msg.h>
#include <sys/random.h>
#include <sys/resource.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <syslog.h>
#include <termios.h>
#include <threads.h>
#include <time.h>
#include <utmp.h>
#include <wchar.h>

extern char **environ;
static int descriptors(void)
{
	int n = 0;
	for (int i = 0; i < 128; i++) n += fcntl(i, F_GETFD) >= 0;
	return n;
}
static long code; static int reached, cleaned, file, zero, null, sv[2], ev, ep, mq, dir; static sem_t sem;
static char room[256]; static struct iovec vec = {room, 4}; static struct msghdr msg = {.msg_iov = &vec, .msg_iovlen = 1};
static struct mmsghdr many = {.msg_hdr = {.msg_iov = &vec, .msg_iovlen = 1}};
static const struct timespec none, tick = {0, 1000};
static int visit(const char *p, const struct stat *s, int t) { return 0; }
static int visit4(const char *p, const struct stat *s, int t, struct FTW *f) { return 0; }
static void nothing(void) {}

#define POINTS(X) \
	X(opendir, { DIR *d = opendir("/etc"); code = d ? 0 : -1; if (d) closedir(d); }) \
	X(readdir, { static DIR *d; if (!d) { int s; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); d = opendir("/etc"); pthread_setcancelstate(s, 0); } code = d && readdir(d) ? 0 : -1; if (d) rewinddir(d); }) \
	X(closedir, { int s; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); DIR *d = opendir("/etc"); pthread_setcancelstate(s, 0); code = d ? closedir(d) : -9; }) \
	X(fdopendir, { DIR *d = fdopendir(dir); code = d ? 0 : -1; if (d) free(d); }) \
	X(scandir, { struct dirent **l; code = scandir("/etc", &l, 0, 0) > 0; }) \
	X(creat, { code = creat("/etc/new", 0600) > 0; }) \
	X(openat, { code = openat(dir, "passwd", O_RDONLY) > 0; }) \
	X(mkstemp, { char n[] = "/etc/tXXXXXX"; code = mkstemp(n) > 0; }) \
	X(mkostemps, { char n[] = "/etc/tXXXXXX.c"; code = mkostemps(n, 2, O_CLOEXEC) > 0; }) \
	X(mkdtemp, { char n[] = "/etc/dXXXXXX"; code = mkdtemp(n) ? 0 : -1; }) \
	X(tmpfile, { FILE *f = tmpfile(); code = f ? 0 : -1; if (f) fclose(f); }) \
	X(posix_openpt, { code = posix_openpt(O_RDWR | O_NOCTTY) > 0; }) \
	X(openpty, { int a, b; code = openpty(&a, &b, 0, 0, 0); if (!code) { int s; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); close(a); close(b); pthread_setcancelstate(s, 0); } }) \
	X(forkpty_bad, { struct winsize w = {0}; int a; pid_t p = forkpty(&a, 0, 0, &w); if (!p) _exit(0); code = p > 0; if (p > 0) { int s; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); waitpid(p, 0, 0); close(a); pthread_setcancelstate(s, 0); } }) \
	X(login_tty, { code = login_tty(-1); }) \
	X(syslog, { syslog(LOG_DEBUG, "x"); code = 0; }) \
	X(openlog, { openlog("x", LOG_NDELAY, LOG_USER); code = 0; }) \
	X(closelog, { closelog(); code = 0; }) \
	X(sem_open, { sem_t *s = sem_open("/velcpoint", O_CREAT, 0600, 1); code = s ? 0 : -1; if (s) sem_close(s); sem_unlink("/velcpoint"); }) \
	X(sem_wait, { sem_post(&sem); code = sem_wait(&sem); }) \
	X(sem_trywait, { sem_post(&sem); code = sem_trywait(&sem); }) \
	X(sem_timedwait, { code = sem_timedwait(&sem, &none); }) \
	X(shm_open, { code = shm_open("/velcpoint", O_CREAT | O_RDWR, 0600) > 0; shm_unlink("/velcpoint"); }) \
	X(getname, { char n[16]; code = pthread_getname_np(pthread_self(), n, 16); }) \
	X(setname, { code = pthread_setname_np(pthread_self(), "x"); }) \
	X(popen, { FILE *f = popen(":", "r"); code = f ? pclose(f) : -1; }) \
	X(system_, { code = system(":"); }) \
	X(system_null, { code = system(0); }) \
	X(spawn, { char *a[] = {"/bin/true", 0}; pid_t p; code = posix_spawn(&p, *a, 0, 0, a, environ); if (!code) { int s; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); waitpid(p, 0, 0); pthread_setcancelstate(s, 0); } }) \
	X(wait_, { code = wait(0); }) \
	X(waitpid_, { code = waitpid(-1, 0, WNOHANG); }) \
	X(wait4_, { struct rusage u; code = wait4(-1, 0, WNOHANG, &u); if (code > 0) code = 1; }) \
	X(wait3_, { code = wait3(0, WNOHANG, 0); if (code > 0) code = 1; }) \
	X(waitid_, { siginfo_t i; code = waitid(P_ALL, 0, &i, WEXITED | WNOHANG); }) \
	X(glob_, { glob_t g; code = glob("/etc/p*", 0, 0, &g); if (!code) globfree(&g); }) \
	X(glob_plain, { glob_t g; code = glob("/etc/passwd", 0, 0, &g); if (!code) globfree(&g); }) \
	X(glob_home, { glob_t g; code = glob("~root", GLOB_TILDE | GLOB_NOCHECK, 0, &g); if (!code) globfree(&g); }) \
	X(ftw_, { code = ftw("/etc", visit, 5); }) \
	X(nftw_, { code = nftw("/etc", visit4, 5, FTW_PHYS); }) \
	X(nftw_file, { code = nftw("/etc/passwd", visit4, 5, FTW_PHYS); }) \
	X(getdate_, { struct tm *t = getdate("x"); code = t ? 0 : getdate_err; }) \
	X(tcdrain_, { code = tcdrain(null); }) \
	X(tcflush_, { code = tcflush(null, TCIFLUSH); }) \
	X(sleep_, { code = sleep(0); }) \
	X(usleep_, { code = usleep(1); }) \
	X(nanosleep_, { code = nanosleep(&tick, 0); }) \
	X(clock_nanosleep_, { code = clock_nanosleep(CLOCK_MONOTONIC, 0, &tick, 0); }) \
	X(thrd_sleep_, { code = thrd_sleep(&tick, 0); }) \
	X(lockf_, { code = lockf(file, F_TEST, 0); }) \
	X(lockf_wait, { code = lockf(file, F_LOCK, 0); }) \
	X(fcntl_get, { code = fcntl(file, F_GETFD); }) \
	X(fcntl_setlkw, { struct flock l = {.l_type = F_RDLCK}; code = fcntl(file, F_SETLKW, &l); }) \
	X(fcntl_setlk, { struct flock l = {.l_type = F_RDLCK}; code = fcntl(file, F_SETLK, &l); }) \
	X(fcntl_ofd, { struct flock l = {.l_type = F_RDLCK}; code = fcntl(file, F_OFD_SETLKW, &l); }) \
	X(flock_, { extern int flock(int, int); code = flock(file, 8); }) \
	X(isastream_, { code = isastream(file); }) \
	X(eventfd_w, { code = eventfd_write(ev, 1); }) \
	X(eventfd_r, { eventfd_t v; eventfd_write(ev, 1); code = eventfd_read(ev, &v); }) \
	X(getentropy_, { code = getentropy(room, 8); }) \
	X(getrandom_, { code = getrandom(room, 8, 0); }) \
	X(sigtimedwait_, { sigset_t s; sigemptyset(&s); sigaddset(&s, SIGUSR2); code = sigtimedwait(&s, 0, &none); }) \
	X(sigwait_, { sigset_t s; int g; sigemptyset(&s); sigaddset(&s, SIGUSR2); raise(SIGUSR2); code = sigwait(&s, &g); }) \
	X(sigwaitinfo_, { sigset_t s; sigemptyset(&s); sigaddset(&s, SIGUSR2); raise(SIGUSR2); code = sigwaitinfo(&s, 0); }) \
	X(read_, { code = read(zero, room, 4); }) \
	X(readv_, { code = readv(zero, &vec, 1); }) \
	X(pread_, { code = pread(file, room, 4, 0); }) \
	X(preadv_, { code = preadv(file, &vec, 1, 0); }) \
	X(preadv2_, { code = preadv2(file, &vec, 1, 0, 0); }) \
	X(write_, { code = write(null, room, 4); }) \
	X(writev_, { code = writev(null, &vec, 1); }) \
	X(pwrite_, { code = pwrite(null, room, 4, 0); }) \
	X(pwritev_, { code = pwritev(null, &vec, 1, 0); }) \
	X(pwritev2_, { code = pwritev2(null, &vec, 1, 0, 0); }) \
	X(fsync_, { code = fsync(file); }) \
	X(fdatasync_, { code = fdatasync(file); }) \
	X(sync_file, { code = syncfs(file); }) \
	X(msync_, { static void *m; if (!m) m = mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0); code = msync(m, 4096, MS_SYNC); }) \
	X(munmap_, { code = munmap(mmap(0, 4096, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0), 4096); }) \
	X(ftruncate_, { code = ftruncate(file, 0); }) \
	X(posix_fallocate_, { code = posix_fallocate(-1, 0, 1); }) \
	X(poll_, { struct pollfd p = {null, POLLOUT}; code = poll(&p, 1, 0); }) \
	X(ppoll_, { code = ppoll(0, 0, &none, 0); }) \
	X(select_, { struct timeval t = {0}; code = select(0, 0, 0, 0, &t); }) \
	X(pselect_, { code = pselect(0, 0, 0, 0, &none, 0); }) \
	X(epoll_wait_, { struct epoll_event e; code = epoll_wait(ep, &e, 1, 0); }) \
	X(epoll_pwait_, { struct epoll_event e; code = epoll_pwait(ep, &e, 1, 0, 0); }) \
	X(send_, { code = send(sv[0], "abcd", 4, MSG_DONTWAIT); }) \
	X(sendto_, { code = sendto(sv[0], "abcd", 4, MSG_DONTWAIT, 0, 0); }) \
	X(sendmsg_, { code = sendmsg(sv[0], &msg, MSG_DONTWAIT); }) \
	X(sendmmsg_, { code = sendmmsg(sv[0], &many, 1, MSG_DONTWAIT); }) \
	X(recv_, { code = recv(-1, room, 4, MSG_DONTWAIT); }) \
	X(recvfrom_, { code = recvfrom(-1, room, 4, MSG_DONTWAIT, 0, 0); }) \
	X(recvmsg_, { code = recvmsg(-1, &msg, MSG_DONTWAIT); }) \
	X(recvmmsg_, { code = recvmmsg(-1, &many, 1, MSG_DONTWAIT, 0); }) \
	X(accept_, { code = accept(-1, 0, 0); }) \
	X(accept4_, { code = accept4(-1, 0, 0, 0); }) \
	X(connect_, { code = connect(-1, 0, 0); }) \
	X(socket_, { code = socket(AF_UNIX, SOCK_STREAM, 0) > 0; }) \
	X(mq_send_, { code = mq_send(mq, "a", 1, 0); }) \
	X(mq_receive_, { code = mq_receive(-1, room, 4, 0); }) \
	X(mq_timedsend_, { code = mq_timedsend(-1, room, 4, 0, &none); }) \
	X(mq_timedreceive_, { code = mq_timedreceive(-1, room, 4, 0, &none); }) \
	X(msgsnd_, { code = msgsnd(-1, room, 1, IPC_NOWAIT); }) \
	X(msgrcv_, { code = msgrcv(-1, room, 1, 0, IPC_NOWAIT); }) \
	X(join, { pthread_t t; code = pthread_create(&t, 0, (void *(*)(void *))nothing, 0); int s; if (!code) { code = pthread_join(t, 0); } }) \
	X(tryjoin, { static pthread_t t; if (!t) pthread_create(&t, 0, (void *(*)(void *))pause, 0); code = pthread_tryjoin_np(t, 0); }) \
	X(mutex, { static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER; code = pthread_mutex_lock(&m) + pthread_mutex_unlock(&m); }) \
	X(mutex_timed, { static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER; code = pthread_mutex_trylock(&m) ? pthread_mutex_timedlock(&m, &none) : 0; }) \
	X(rwlock, { static pthread_rwlock_t m = PTHREAD_RWLOCK_INITIALIZER; code = pthread_rwlock_rdlock(&m) + pthread_rwlock_unlock(&m); }) \
	X(barrier, { static pthread_barrier_t b; pthread_barrier_init(&b, 0, 1); code = pthread_barrier_wait(&b); }) \
	X(cond_timed, { static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER; static pthread_cond_t c = PTHREAD_COND_INITIALIZER; pthread_mutex_trylock(&m); code = pthread_cond_timedwait(&c, &m, &none); }) \
	X(once, { static pthread_once_t o; code = pthread_once(&o, nothing); }) \
	X(testcancel, { pthread_testcancel(); code = 0; }) \
	X(setcanceltype, { int t; code = pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, &t); pthread_setcanceltype(t, 0); }) \
	X(yield, { code = sched_yield(); }) \
	X(fopen_, { FILE *f = fopen("/etc/passwd", "r"); code = f ? fgetc(f) : -1; if (f) fclose(f); }) \
	X(freopen_, { FILE *f = fopen("/etc/passwd", "r"); f = freopen("/dev/null", "r", f); code = f ? 0 : -1; if (f) fclose(f); }) \
	X(printf_, { FILE *f = fopen("/dev/null", "w"); code = fprintf(f, "%d", 5); fflush(f); fclose(f); }) \
	X(dprintf_, { code = dprintf(null, "abc"); }) \
	X(perror_, { FILE *f = stderr; code = 0; psignal(1, "s"); perror("p"); }) \
	X(fmtmsg_, { code = fmtmsg(MM_PRINT, "a:b", MM_INFO, "c", "d", "e:f:1"); }) \
	X(getpwnam_, { code = getpwnam("user") ? 0 : -1; }) \
	X(getpwent_, { setpwent(); code = getpwent() ? 0 : -1; endpwent(); }) \
	X(getgrnam_, { code = getgrnam("group") ? 0 : -1; }) \
	X(getgrouplist_, { gid_t g[4]; int n = 4; code = getgrouplist("user", 3, g, &n); }) \
	X(getusershell_, { extern char *getusershell(void); extern void endusershell(void); code = getusershell() ? 0 : -1; endusershell(); }) \
	X(localtime_, { time_t t = 0; code = localtime(&t)->tm_hour; }) \
	X(realpath_, { code = realpath("/etc/passwd", room) ? 0 : -1; }) \
	X(getlogin_, { code = getlogin() ? 0 : -1; }) \
	X(ttyname_, { code = ttyname(null) ? 0 : -1; }) \
	X(malloc_, { free(malloc(1 << 20)); code = 0; }) \
	X(dup_, { code = dup(null) > 0; }) \
	X(pipe_, { int p[2]; code = pipe(p); }) \
	X(sigsuspend_masked, { code = pthread_kill(pthread_self(), 0); }) \
	X(timer, { timer_t t; struct sigevent e = {.sigev_notify = SIGEV_NONE}; code = timer_create(CLOCK_MONOTONIC, &e, &t); if (!code) timer_delete(t); }) \
	X(daemon_child, { code = 0; pid_t p = fork(); if (!p) { int r = daemon(1, 1); _exit(r ? 3 : 4); } int s, w = 0; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); waitpid(p, &w, 0); printf("  child %x\n", w); pthread_setcancelstate(s, 0); }) \
	X(daemon_null, { code = 0; pid_t p = fork(); if (!p) { int r = daemon(0, 0); _exit(r ? 3 : 4); } int s, w = 0; pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &s); waitpid(p, &w, 0); printf("  child %x\n", w); pthread_setcancelstate(s, 0); })

#define DEFINE(name, ...) static void run_##name(void) __VA_ARGS__
POINTS(DEFINE)
struct job { void (*run)(void); int state; };
static void clean(void *p) { cleaned++; }
static void *body(void *p)
{
	struct job *j = p;
	sigset_t s; sigemptyset(&s); sigaddset(&s, SIGUSR2); pthread_sigmask(SIG_BLOCK, &s, 0);
	pthread_cleanup_push(clean, 0);
	pthread_setcancelstate(j->state, 0); pthread_cancel(pthread_self());
	errno = 0; j->run(); int e = errno;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	reached = 1; printf("  result %ld errno %d\n", code, code < 0 ? e : 0);
	pthread_cleanup_pop(0);
	return 0;
}
int main(void)
{
	alarm(60); setvbuf(stdout, 0, _IOLBF, 0);
	put("/etc/passwd", "user:x:1:5::/:\n"); put("/etc/group", "group:x:7:user\n"); put("/etc/dates", "%Y\n"); setenv("DATEMSK", "/etc/dates", 1);
	file = open("/etc/passwd", O_RDWR); zero = open("/dev/zero", O_RDONLY); null = open("/dev/null", O_WRONLY); dir = open("/etc", O_RDONLY | O_DIRECTORY);
	socketpair(AF_UNIX, SOCK_DGRAM, 0, sv); ev = eventfd(0, EFD_NONBLOCK); ep = epoll_create1(0); sem_init(&sem, 0, 0);
	mq = mq_open("/velcpoints", O_CREAT | O_RDWR | O_NONBLOCK, 0600, 0);
	static const struct { const char *name; void (*run)(void); } list[] = {
#define ROW(name, ...) {#name, run_##name},
		POINTS(ROW)};
	for (unsigned i = 0; i < 2 * sizeof list / sizeof *list; i++) {
		struct job j = {list[i / 2].run, i & 1 ? PTHREAD_CANCEL_MASKED : PTHREAD_CANCEL_ENABLE}; pthread_t t; void *r;
		reached = cleaned = 0; code = 0; int before = descriptors();
		pthread_create(&t, 0, body, &j); pthread_join(t, &r);
		printf("pending %s%s: canceled %d reached %d cleaned %d leaked %d\n", list[i / 2].name, i & 1 ? " masked" : "", r == PTHREAD_CANCELED, reached, cleaned, descriptors() - before);
		for (int f = before; f < 128; f++) if (descriptors() > before) close(127 + before - f); else break;
	}
	mq_unlink("/velcpoints");
	return 0;
}

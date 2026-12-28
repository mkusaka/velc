/* Cancellation, robust priority inheritance and allocator replacement.
 * Prints only facts that do not depend on scheduling, so that the same
 * program can be compared between two C libraries. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int pipes[2], socks[2], listener, epfd;
static sem_t sem, entered, go;
static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
static pthread_t idle;
static pid_t child;
static int cleaned, reached;

static void cleanup(void *p) { cleaned = 1; (void)p; }
static void unlock(void *p) { cleaned = 1 + pthread_mutex_unlock(p); }
static char byte;
static struct iovec vec = {&byte, 1};
static struct timespec far(void) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); t.tv_sec += 60; return t; }

static void p_read(void) { read(pipes[0], &byte, 1); }
static void p_readv(void) { readv(pipes[0], &vec, 1); }
static void p_poll(void) { struct pollfd f = {pipes[0], POLLIN, 0}; poll(&f, 1, -1); }
static void p_ppoll(void) { struct pollfd f = {pipes[0], POLLIN, 0}; ppoll(&f, 1, 0, 0); }
static void p_select(void) { fd_set s; FD_ZERO(&s); FD_SET(pipes[0], &s); select(pipes[0] + 1, &s, 0, 0, 0); }
static void p_pselect(void) { fd_set s; FD_ZERO(&s); FD_SET(pipes[0], &s); pselect(pipes[0] + 1, &s, 0, 0, 0, 0); }
static void p_epoll(void) { struct epoll_event e; epoll_wait(epfd, &e, 1, -1); }
static void p_recv(void) { recv(socks[0], &byte, 1, 0); }
static void p_recvfrom(void) { recvfrom(socks[0], &byte, 1, 0, 0, 0); }
static void p_recvmsg(void) { struct msghdr m = {.msg_iov = &vec, .msg_iovlen = 1}; recvmsg(socks[0], &m, 0); }
static void p_accept(void) { accept(listener, 0, 0); }
static void p_accept4(void) { accept4(listener, 0, 0, SOCK_CLOEXEC); }
static void p_sleep(void) { sleep(60); }
static void p_usleep(void) { usleep(60000000); }
static void p_nanosleep(void) { struct timespec t = {60, 0}; nanosleep(&t, 0); }
static void p_clock(void) { struct timespec t = {60, 0}; clock_nanosleep(CLOCK_MONOTONIC, 0, &t, 0); }
static void p_pause(void) { pause(); }
static void p_sigsuspend(void) { sigset_t s; sigemptyset(&s); sigsuspend(&s); }
static void p_sigwait(void) { sigset_t s; int n; sigemptyset(&s); sigaddset(&s, SIGUSR2); sigwait(&s, &n); }
static void p_sigtimedwait(void) { sigset_t s; struct timespec t = {60, 0}; sigemptyset(&s); sigaddset(&s, SIGUSR2); sigtimedwait(&s, 0, &t); }
static void p_waitpid(void) { int s; waitpid(child, &s, 0); }
static void p_waitid(void) { siginfo_t i; waitid(P_PID, child, &i, WEXITED); }
static void p_join(void) { pthread_join(idle, 0); }
static void p_sem(void) { sem_wait(&sem); }
static void p_semtimed(void) { struct timespec t = far(); sem_timedwait(&sem, &t); }
static void p_system(void) { system("exec sleep 3 >/dev/null 2>&1"); }
static void p_cond(void) {
	pthread_mutex_lock(&mutex);
	pthread_cleanup_push(unlock, &mutex);
	for (;;) pthread_cond_wait(&cond, &mutex);
	pthread_cleanup_pop(1);
}
static void p_condtimed(void) {
	struct timespec t = far();
	pthread_mutex_lock(&mutex);
	pthread_cleanup_push(unlock, &mutex);
	for (;;) pthread_cond_timedwait(&cond, &mutex, &t);
	pthread_cleanup_pop(1);
}
static void p_async(void) { int old = -1; pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, &old); for (;;) __asm__ volatile("" ::: "memory"); }

static const struct { const char *name; void (*run)(void); } points[] = {
#define P(n) {#n, p_##n}
	P(read), P(readv), P(poll), P(ppoll), P(select), P(pselect), P(epoll), P(recv), P(recvfrom),
	P(recvmsg), P(accept), P(accept4), P(sleep), P(usleep), P(nanosleep), P(clock), P(pause),
	P(sigsuspend), P(sigwait), P(sigtimedwait), P(waitpid), P(waitid), P(join), P(sem), P(semtimed),
	P(system), P(cond), P(condtimed), P(async),
};
struct job { void (*run)(void); int before; };
static void *body(void *p) {
	struct job *j = p;
	pthread_cleanup_push(cleanup, 0);
	if (j->before) {
		/* Pending before the call: the point must act without blocking. */
		pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
		sem_post(&entered);
		while (sem_wait(&go)) ;
		pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, 0);
	} else sem_post(&entered);
	j->run();
	pthread_cleanup_pop(0);
	reached = 1;
	return 0;
}
static void *sleeper(void *p) { (void)p; pause(); return 0; }

static void pending_then_block(void *(*f)(void *), const char *name) {
	pthread_t t; void *r;
	pthread_create(&t, 0, f, 0);
	usleep(20000);
	int c = pthread_cancel(t);
	int j = pthread_join(t, &r);
	printf("%s cancel=%d join=%d canceled=%d\n", name, c, j, r == PTHREAD_CANCELED);
}
/* A disabled thread keeps its blocking call and is cancelled once enabled. */
static void *disabled(void *p) {
	(void)p; int old = -1;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &old);
	struct timespec t = {5, 0}; /* The request ends it early, even on a loaded machine. */
	int r = nanosleep(&t, 0);
	printf("disabled old=%d sleep=%d\n", old, r);
	pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, &old);
	printf("enabled old=%d\n", old);
	pthread_testcancel();
	return 0;
}
/* A masked thread sees ECANCELED once and is disabled afterwards. */
static void *masked(void *p) {
	(void)p; int old = -1;
	pthread_setcancelstate(PTHREAD_CANCEL_MASKED, 0);
	errno = 0;
	int r = read(pipes[0], &byte, 1), e = errno;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &old);
	printf("masked read=%d %s old=%d\n", r, strerror(e), old);
	return (void *)7;
}
/* The same for a semaphore. A disabled thread keeps waiting until the token comes. */
static void *semaphore(void *state) {
	int old = -1;
	pthread_setcancelstate((int)(long)state, 0);
	errno = 0;
	int r = sem_wait(&sem), e = errno;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &old);
	printf("semaphore state=%ld wait=%d %s old=%d\n", (long)state, r, strerror(e), old);
	return (void *)7;
}
/* Buffered streams are not cancellation points in musl. */
static void *streams(void *p) {
	(void)p;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	usleep(60000);
	pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, 0);
	FILE *f = fopen("/dev/null", "r+");
	int a = f != 0, b = fputs("x", f) >= 0, c = fflush(f), d = fclose(f);
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	printf("streams %d %d %d %d\n", a, b, c, d);
	return 0;
}
static void on_usr1(int s) { (void)s; }
/* The request arrives in a handler nested inside a cancellation point. */
static void busy(int s) { (void)s; for (volatile int i = 0; i < 40000000; i++) ; }
static void *nested(void *p) { (void)p; char b; for (;;) read(pipes[0], &b, 1); return 0; }
static void *mask_probe(void *p) { sigset_t s; pthread_sigmask(SIG_SETMASK, 0, &s); *(int *)p = sigismember(&s, 33); return 0; }

static pthread_mutex_t rpi;
static void *die_holding(void *p) { *(int *)p = pthread_mutex_lock(&rpi); return 0; }
static void *waiter(void *p) { (void)p; int r = pthread_mutex_lock(&rpi); if (r == EOWNERDEAD) { pthread_mutex_consistent(&rpi); } if (r == 0 || r == EOWNERDEAD) pthread_mutex_unlock(&rpi); return (void *)(long)r; }
static void *hold_then_die(void *p) { pthread_mutex_lock(&rpi); sem_post(&entered); usleep(50000); return p; }

/* A pop without its push. This is undefined in POSIX; musl goes on. */
static int popped;
static void pop(void *p) { popped = popped * 10 + (int)(long)p; }
static void *unpaired(void *p) {
	struct __ptcb first, second, alone = {pop, (void *)3, 0};
	(void)p;
	_pthread_cleanup_push(&first, pop, (void *)1);
	_pthread_cleanup_push(&second, pop, (void *)2);
	_pthread_cleanup_pop(&first, 1);
	printf("pop first=%d", popped);
	_pthread_cleanup_pop(&second, 0);
	_pthread_cleanup_pop(&second, 1);
	printf(" second=%d", popped);
	_pthread_cleanup_pop(&alone, 1);
	printf(" alone=%d", popped);
	/* Nothing is left for the end of the thread. */
	return 0;
}
static void robust(int type) {
	pthread_mutexattr_t a; pthread_t t, w; int r = -1; void *v; struct timespec ts;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_setrobust(&a, PTHREAD_MUTEX_ROBUST);
	int s = pthread_mutexattr_setprotocol(&a, PTHREAD_PRIO_INHERIT);
	pthread_mutexattr_settype(&a, type);
	printf("rpi type=%d protocol=%d init=%d", type, s, pthread_mutex_init(&rpi, &a));
	pthread_create(&t, 0, die_holding, &r); pthread_join(t, 0);
	printf(" died=%d try=%d", r, pthread_mutex_trylock(&rpi));
	printf(" consistent=%d unlock=%d", pthread_mutex_consistent(&rpi), pthread_mutex_unlock(&rpi));
	printf(" unowned=%d", pthread_mutex_unlock(&rpi));
	printf(" relock=%d", pthread_mutex_lock(&rpi));
	clock_gettime(CLOCK_REALTIME, &ts); ts.tv_nsec += 20000000; if (ts.tv_nsec >= 1000000000) { ts.tv_nsec -= 1000000000; ts.tv_sec++; }
	int timed = pthread_mutex_timedlock(&rpi, &ts);
	printf(" timed=%d try=%d", timed, pthread_mutex_trylock(&rpi));
	while (!pthread_mutex_unlock(&rpi)) printf(" u");
	/* A waiter queued in the kernel inherits from a dying owner. */
	pthread_create(&t, 0, hold_then_die, 0); while (sem_wait(&entered)) ;
	pthread_create(&w, 0, waiter, 0); pthread_join(t, 0); pthread_join(w, &v);
	printf(" inherited=%ld", (long)v);
	/* Unlocking without recovery makes the mutex permanently unusable. */
	pthread_create(&t, 0, die_holding, &r); pthread_join(t, 0);
	int again = pthread_mutex_lock(&rpi);
	int drop = pthread_mutex_unlock(&rpi);
	int lost = pthread_mutex_lock(&rpi);
	printf(" again=%d drop=%d lost=%d try=%d\n", again, drop, lost, pthread_mutex_trylock(&rpi));
	pthread_mutex_destroy(&rpi);
}

int main(void) {
	sigset_t set; pthread_t t;
	setvbuf(stdout, 0, _IONBF, 0);
	sigemptyset(&set); sigaddset(&set, SIGUSR2); pthread_sigmask(SIG_BLOCK, &set, 0);
	pipe(pipes); socketpair(AF_UNIX, SOCK_STREAM, 0, socks);
	listener = socket(AF_UNIX, SOCK_STREAM, 0); listen(listener, 1);
	epfd = epoll_create1(0); struct epoll_event e = {EPOLLIN, {0}}; epoll_ctl(epfd, EPOLL_CTL_ADD, pipes[0], &e);
	sem_init(&sem, 0, 0); sem_init(&entered, 0, 0); sem_init(&go, 0, 0);
	if (!(child = fork())) { pause(); _exit(0); }
	pthread_create(&idle, 0, sleeper, 0);
	for (unsigned i = 0; i < sizeof points / sizeof *points; i++) for (int before = 0; before < 2; before++) {
		struct job j = {points[i].run, before}; void *r = 0;
		cleaned = reached = 0;
		pthread_create(&t, 0, body, &j);
		while (sem_wait(&entered)) ;
		if (!before) usleep(8000);
		int c = pthread_cancel(t);
		if (before) sem_post(&go);
		int k = pthread_join(t, &r);
		int free_mutex = pthread_mutex_trylock(&mutex); if (!free_mutex) pthread_mutex_unlock(&mutex);
		printf("%s/%d cancel=%d join=%d canceled=%d cleaned=%d reached=%d mutex=%d\n", points[i].name, before,
		       c, k, r == PTHREAD_CANCELED, cleaned, reached, free_mutex);
	}
	/* Nothing above may have consumed a token, a child, or the idle thread. */
	int value; sem_post(&sem); sem_getvalue(&sem, &value);
	printf("sem=%d wait=%d\n", value, sem_wait(&sem));
	/* A pending request comes before a token that is there. */
	for (int timed = 0; timed < 2; timed++) {
		struct job j = {timed ? p_semtimed : p_sem, 1}; void *r = 0;
		sem_post(&sem);
		cleaned = reached = 0;
		pthread_create(&t, 0, body, &j);
		while (sem_wait(&entered)) ;
		pthread_cancel(t); sem_post(&go); pthread_join(t, &r);
		sem_getvalue(&sem, &value);
		printf("token canceled=%d cleaned=%d reached=%d value=%d\n", r == PTHREAD_CANCELED, cleaned, reached, value);
		while (!sem_trywait(&sem)) ;
	}
	for (long state = PTHREAD_CANCEL_DISABLE; state <= PTHREAD_CANCEL_MASKED; state++) {
		void *r = 0;
		pthread_create(&t, 0, semaphore, (void *)state);
		usleep(20000);
		pthread_cancel(t);
		usleep(20000);
		sem_post(&sem);
		int k = pthread_join(t, &r);
		sem_getvalue(&sem, &value);
		printf("semaphore join=%d canceled=%d value=%d\n", k, r == PTHREAD_CANCELED, value);
		while (!sem_trywait(&sem)) ;
	}
	struct sigaction act; sigaction(SIGINT, 0, &act);
	printf("system rc=%d\n", system("exit 3"));
	pending_then_block(disabled, "disabled"); pending_then_block(masked, "masked"); pending_then_block(streams, "streams");
	signal(SIGUSR1, on_usr1);
	struct sigaction b = {.sa_handler = busy}; sigaction(SIGUSR1, &b, 0);
	pthread_create(&t, 0, nested, 0); usleep(10000); pthread_kill(t, SIGUSR1); usleep(3000);
	void *r; printf("nested cancel=%d", pthread_cancel(t)); printf(" join=%d", pthread_join(t, &r)); printf(" canceled=%d\n", r == PTHREAD_CANCELED);
	int member = -1; pthread_create(&t, 0, mask_probe, &member); pthread_join(t, 0); printf("mask=%d\n", member);
	int old = -1;
	printf("types %d %d", pthread_setcanceltype(2, &old), old); printf(" %d %d", pthread_setcanceltype(1, &old), old); printf(" %d %d\n", pthread_setcanceltype(0, &old), old);
	printf("states %d %d\n", pthread_setcancelstate(3, &old), pthread_setcancelstate(-1, &old));
	printf("idle cancel=%d", pthread_cancel(idle)); printf(" join=%d", pthread_join(idle, &r)); printf(" canceled=%d\n", r == PTHREAD_CANCELED);
	kill(child, SIGKILL); int st = 0; printf("child=%d", waitpid(child, &st, 0) == child); printf(" sig=%d\n", WTERMSIG(st));
	pthread_create(&t, 0, unpaired, 0); pthread_join(t, 0); printf(" end=%d\n", popped);
	robust(PTHREAD_MUTEX_NORMAL); robust(PTHREAD_MUTEX_ERRORCHECK); robust(PTHREAD_MUTEX_RECURSIVE);
	return 0;
}

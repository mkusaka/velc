/* POSIX timers of every kind, mostly those that run a function in a thread. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <pthread.h>
#include <semaphore.h>
#include <sys/resource.h>
#include <time.h>

static sem_t done, go;
static pthread_key_t key;
static __thread int fresh = 40;
static __thread char zeros[5000];
static __thread int errors;
static volatile int count, value, local, blocked, destroyed, running, together, unwound, bound;
static timer_t own;
static pthread_t first;
static void *place;
static volatile int others, moved, dirty, state, type;

/* No call may find the type that a destructor leaves. */
static void destroy(void *p) { destroyed += (int)(intptr_t)p; pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, 0); }
static void undo(void *p) { unwound += (int)(intptr_t)p; }
static void enter(union sigval v)
{
	sigset_t s;
	if (running++) together = 1;
	value = v.sival_int;
	local = ++fresh;
	/* musl runs every call in one thread, from one place of its stack, with new thread data and modes. */
	if (count) others += !pthread_equal(first, pthread_self()), moved += place != (void *)&s;
	first = pthread_self(), place = &s;
	for (size_t i = 0; i < sizeof zeros; i++) dirty += zeros[i];
	dirty += errors;
	memset(zeros, 1, sizeof zeros), errors = 1;
	int old;
	pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, &old), state += old;
	pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, &old), type += old;
	pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, &old);
	pthread_sigmask(SIG_BLOCK, 0, &s);
	blocked = sigismember(&s, SIGUSR1) && sigismember(&s, SIGTERM);
	/* The next call finds them blocked again. */
	pthread_sigmask(SIG_UNBLOCK, &s, 0);
	pthread_setspecific(key, (void *)1);
	count++;
}
static void leave(void)
{
	running--;
	sem_post(&done);
}
static void plain(union sigval v) { enter(v); leave(); }
static void exits(union sigval v)
{
	enter(v);
	pthread_cleanup_push(undo, (void *)1);
	leave();
	pthread_exit(0);
	pthread_cleanup_pop(0);
}
static void cancelled(union sigval v)
{
	enter(v);
	pthread_cleanup_push(undo, (void *)1);
	pthread_cancel(pthread_self());
	leave();
	pthread_testcancel();
	pthread_cleanup_pop(0);
	unwound = -100;
}
static void unsettled(union sigval v)
{
	enter(v);
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, 0);
	pthread_cancel(pthread_self());
	leave();
}
static void measured(union sigval v)
{
	pthread_attr_t a;
	size_t n = 0;
	pthread_getattr_np(pthread_self(), &a);
	pthread_attr_getstacksize(&a, &n);
	bound = n >= 300000 && n < 400000;
	plain(v);
}
static void slow(union sigval v)
{
	enter(v);
	sem_wait(&go);
	leave();
}
static void once(union sigval v)
{
	enter(v);
	if (timer_delete(own)) value = -1;
	leave();
}

static const struct itimerspec soon = {{0, 0}, {0, 2000000}}, often = {{0, 2000000}, {0, 2000000}}, never = {{0, 0}, {0, 0}}, late = {{3, 7}, {5000, 0}};
static void nap(int ms) { nanosleep(&(struct timespec){0, ms * 1000000L}, 0); }

static void repeat(const char *name, void (*f)(union sigval), pthread_attr_t *a)
{
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = f, .sigev_value.sival_int = 71, .sigev_notify_attributes = a};
	timer_t t = 0;
	count = value = local = blocked = destroyed = running = together = unwound = bound = others = moved = dirty = state = type = 0;
	printf("%s\n", name);
	R("create", timer_create(CLOCK_MONOTONIC, &e, &t));
	if (!t) return;
	/* The event may change now. */
	memset(&e, 0x5a, sizeof e);
	R("start", timer_settime(t, 0, &often, 0));
	for (int i = 0; i < 6; i++) sem_wait(&done);
	R("stop", timer_settime(t, 0, &never, 0));
	nap(40);
	printf("count %d value %d local %d blocked %d destroyed %d together %d unwound %d bound %d\n", count >= 6, value,
	       local, blocked, destroyed == count, together, unwound == count ? 1 : unwound, bound);
	printf("others %d moved %d dirty %d state %d type %d\n", others, moved, dirty, state, type);
	while (!sem_trywait(&done));
	R("delete", timer_delete(t));
}

/* Every timer leaves with its thread, its stack and its entry in the kernel, which
   allows only a small number of them here. */
static long pages(void)
{
	long n = 0;
	FILE *f = fopen("/proc/self/statm", "r");
	if (fscanf(f, "%ld", &n) != 1) exit(9);
	fclose(f);
	return n;
}
static void leftovers(void)
{
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = plain};
	struct rlimit old, few;
	struct stat tasks;
	pthread_attr_t a;
	timer_t t;
	int bad = 0;
	puts("leftovers");
	pthread_attr_init(&a);
	pthread_attr_setstacksize(&a, (size_t)-1 / 8);
	e.sigev_notify_attributes = &a;
	R("no memory", timer_create(CLOCK_MONOTONIC, &e, &t));
	pthread_attr_setstacksize(&a, 1 << 20);
	getrlimit(RLIMIT_SIGPENDING, &old);
	few = old, few.rlim_cur = 60;
	setrlimit(RLIMIT_SIGPENDING, &few);
	long before = pages();
	for (int i = 0; i < 200 && !bad; i++) {
		if (timer_create(CLOCK_MONOTONIC, &e, &t)) bad = errno;
		else bad = timer_delete(t);
		/* Two links and one for each thread. */
		while (stat("/proc/self/task", &tasks), tasks.st_nlink > 3) nap(1);
	}
	printf("bad %d stacks %d\n", bad, (pages() - before) * sysconf(_SC_PAGESIZE) > 50 << 20);
	setrlimit(RLIMIT_SIGPENDING, &old);
}

static volatile int caught;
static void handler(int s, siginfo_t *i, void *c) { (void)c; caught = s * 1000 + i->si_value.sival_int * 10 + (i->si_code == SI_TIMER); }

int main(void)
{
	struct itimerspec now;
	timer_t t = (timer_t)(intptr_t)1234;
	alarm(20);
	setvbuf(stdout, 0, _IOLBF, 0);
	sem_init(&done, 0, 0);
	sem_init(&go, 0, 0);
	pthread_key_create(&key, destroy);

	repeat("plain", plain, 0);
	repeat("exits", exits, 0);
	repeat("cancelled", cancelled, 0);
	repeat("unsettled", unsettled, 0);
	pthread_attr_t a;
	pthread_attr_init(&a);
	pthread_attr_setstacksize(&a, 300000);
	repeat("attributes", measured, &a);

	leftovers();

	puts("failures");
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = plain, .sigev_value.sival_int = 8};
	/* With SIGEV_THREAD and a bad clock musl waits forever: its new thread is
	   cancelled before it answers. threads/timer_async.c has that case. */
	e.sigev_notify = SIGEV_NONE;
	R("bad clock", timer_create(12345, &e, &t));
	printf("untouched %d\n", t == (timer_t)(intptr_t)1234);
	e.sigev_notify = 3;
	R("bad kind", timer_create(CLOCK_MONOTONIC, &e, &t));
	e.sigev_notify = SIGEV_SIGNAL;
	e.sigev_signo = 200;
	R("bad signal", timer_create(CLOCK_MONOTONIC, &e, &t));
	e.sigev_notify = SIGEV_THREAD_ID;
	e.sigev_signo = SIGUSR1;
	e.sigev_notify_thread_id = 1;
	R("bad thread", timer_create(CLOCK_MONOTONIC, &e, &t));

	puts("handle");
	e.sigev_notify = SIGEV_THREAD;
	R("create", timer_create(CLOCK_REALTIME, &e, &t));
	printf("negative %d\n", (intptr_t)t < 0);
	R("settime", timer_settime(t, 0, &late, 0));
	R("gettime", timer_gettime(t, &now));
	printf("%lld %ld %d\n", (long long)now.it_interval.tv_sec, now.it_interval.tv_nsec, now.it_value.tv_sec > 4900);
	R("bad time", timer_settime(t, 0, &(struct itimerspec){{0, 0}, {0, 1000000000}}, 0));
	R("old", timer_settime(t, TIMER_ABSTIME, &never, &now));
	printf("%lld %ld %d\n", (long long)now.it_interval.tv_sec, now.it_interval.tv_nsec, now.it_value.tv_sec > 4900);
	R("overrun", timer_getoverrun(t));
	R("delete", timer_delete(t));

	puts("overrun");
	count = 0;
	e.sigev_notify_function = slow;
	R("create", timer_create(CLOCK_MONOTONIC, &e, &t));
	R("start", timer_settime(t, 0, &often, 0));
	nap(60);
	printf("while running %d\n", count);
	sem_post(&go);
	sem_wait(&done);
	nap(20);
	printf("overrun %d\n", timer_getoverrun(t) > 3);
	R("delete while running", timer_delete(t));
	sem_post(&go);
	sem_wait(&done);
	nap(20);
	printf("after delete %d\n", count);

	puts("delete in the function");
	e.sigev_notify_function = once;
	count = 0;
	R("create", timer_create(CLOCK_MONOTONIC, &e, &own));
	R("start", timer_settime(own, 0, &often, 0));
	sem_wait(&done);
	nap(30);
	printf("count %d value %d\n", count, value);

	/* Many at once, and the clock of the caller. */
	timer_t many[20];
	int bad = 0;
	e.sigev_notify_function = plain;
	for (int i = 0; i < 20; i++) bad += timer_create(i & 1 ? CLOCK_THREAD_CPUTIME_ID : CLOCK_BOOTTIME, &e, &many[i]) != 0;
	for (int i = 0; i < 20; i++) bad += timer_settime(many[i], 0, &soon, 0) != 0;
	for (volatile int i = 0; !bad && i < 20;) if (!sem_trywait(&done)) i++;
	for (int i = 0; i < 20; i++) bad += timer_delete(many[i]) != 0;
	printf("many %d\n", bad);

	puts("signals");
	sigaction(SIGUSR2, &(struct sigaction){.sa_sigaction = handler, .sa_flags = SA_SIGINFO}, 0);
	sigaction(SIGALRM, &(struct sigaction){.sa_sigaction = handler, .sa_flags = SA_SIGINFO}, 0);
	e.sigev_signo = SIGUSR2;
	for (int kind = 0; kind < 5; kind += kind ? 3 : 1) {
		e.sigev_notify = kind;
		e.sigev_notify_thread_id = gettid();
		R("create", timer_create(CLOCK_MONOTONIC, &e, &t));
		caught = 0;
		R("start", timer_settime(t, 0, &soon, 0));
		for (int i = 0; i < 20 && !caught; i++) nap(2);
		printf("kind %d caught %d\n", kind, caught);
		R("delete", timer_delete(t));
		R("delete again", timer_delete(t));
		R("gone", timer_gettime(t, &now));
	}
	R("no event", timer_create(CLOCK_MONOTONIC, 0, &t));
	caught = 0;
	timer_settime(t, 0, &soon, 0);
	for (int i = 0; i < 20 && !caught; i++) nap(2);
	printf("caught %d\n", caught / 1000);
	R("delete", timer_delete(t));
}

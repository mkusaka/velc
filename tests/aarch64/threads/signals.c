/* Condition variables, mutexes and semaphores under contention. No token may
   be lost or made up, whatever ends a wait: a signal, a broadcast, a deadline
   or a cancellation. A waiter frees its condition as soon as it returns, which
   POSIX allows because nothing is blocked on it any more. So may a thread that
   broadcasts. */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

enum { THREADS = 6, TOKENS = 30000, ROUNDS = 6000 };
static pthread_mutex_t m; static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static int tokens, done, inside, broken; static long taken, timeouts;

static struct timespec after(long ns)
{
	struct timespec t; clock_gettime(CLOCK_REALTIME, &t);
	t.tv_nsec += ns; if (t.tv_nsec >= 1000000000) { t.tv_nsec -= 1000000000; t.tv_sec++; }
	return t;
}
static void unlock(void *p) { inside = 0; pthread_mutex_unlock(p); }
static void *consumer(void *p)
{
	unsigned seed = (unsigned)(size_t)p; long mine = 0;
	pthread_mutex_lock(&m); pthread_cleanup_push(unlock, &m);
	if (inside++) broken = 1;
	for (;;) {
		while (!tokens && !done) {
			inside--; int e;
			if (seed & 1) { struct timespec t = after(1000 + rand_r(&seed) % 100000); e = pthread_cond_timedwait(&c, &m, &t); seed |= 1; }
			else e = pthread_cond_wait(&c, &m);
			if (inside++) broken = 1;
			if (e == ETIMEDOUT) timeouts++; else if (e) broken = 2;
		}
		if (!tokens) break;
		tokens--; taken++; mine++;
	}
	pthread_cleanup_pop(1);
	return 0;
}
static void tokens_test(int type)
{
	pthread_mutexattr_t a; pthread_mutexattr_init(&a); pthread_mutexattr_settype(&a, type); pthread_mutex_init(&m, &a);
	pthread_t t[THREADS]; tokens = done = inside = 0; taken = 0;
	for (int i = 0; i < THREADS; i++) pthread_create(t + i, 0, consumer, (void *)(size_t)(i + 1));
	for (int i = 0; i < TOKENS; i++) {
		pthread_mutex_lock(&m); tokens++; if (i & 1) pthread_cond_signal(&c); pthread_mutex_unlock(&m);
		if (i & 1) continue;
		if (i % 64) pthread_cond_signal(&c); else pthread_cond_broadcast(&c);
	}
	pthread_mutex_lock(&m); done = 1; pthread_cond_broadcast(&c); pthread_mutex_unlock(&m);
	for (int i = 0; i < THREADS; i++) pthread_join(t[i], 0);
	printf("type %d: taken %ld left %d broken %d\n", type, taken, tokens, broken);
}

struct once { pthread_mutex_t m; pthread_cond_t c; int ready; };
static void *setter(void *p)
{
	struct once *o = p;
	pthread_mutex_lock(&o->m); o->ready = 1; pthread_cond_signal(&o->c); pthread_mutex_unlock(&o->m);
	return 0;
}
static void short_lives(void)
{
	int bad = 0;
	for (int i = 0; i < ROUNDS; i++) {
		struct once *o = malloc(sizeof *o); pthread_mutex_init(&o->m, 0); pthread_cond_init(&o->c, 0); o->ready = 0;
		pthread_t t; pthread_create(&t, 0, setter, o);
		pthread_mutex_lock(&o->m);
		while (!o->ready) {
			if (i & 1) { struct timespec d = after(20000); pthread_cond_timedwait(&o->c, &o->m, &d); }
			else pthread_cond_wait(&o->c, &o->m);
		}
		pthread_mutex_unlock(&o->m);
		if (pthread_cond_destroy(&o->c)) bad++;
		memset(&o->c, 90, sizeof o->c); /* The signal may not touch it any more. */
		pthread_join(t, 0);
		for (size_t k = 0; k < sizeof o->c; k++) if (((char *)&o->c)[k] != 90) { bad++; break; }
		free(o);
	}
	printf("short lives: bad %d\n", bad);
}

/* The one who broadcasts may end the condition at once, also while a waiter gives
   up. The page of the condition is taken away during the wait, so the first use
   by a waiter that gives up faults, and the handler holds it there until the
   condition has ended. If the broadcast waits for that waiter, as in musl, the
   handler lets it go on after a while. */
static struct { pthread_cond_t c; char rest[65536 - sizeof(pthread_cond_t)]; } *page;
static pthread_mutex_t em = PTHREAD_MUTEX_INITIALIZER;
static volatile int event, giving_up, over;
static void pause_ms(int ms) { struct timespec t = { 0, ms * 1000000L }; nanosleep(&t, 0); }
static void hold(int sig)
{
	(void)sig; giving_up = 1;
	for (int i = 0; i < 100 && !over; i++) pause_ms(2);
}
static void leave(void *p) { pthread_mutex_unlock(p); }
static void *witness(void *timed)
{
	struct timespec d = after(30000000);
	pthread_mutex_lock(&em); pthread_cleanup_push(leave, &em);
	giving_up = -1;
	while (!event) if (timed) pthread_cond_timedwait(&page->c, &em, &d); else pthread_cond_wait(&page->c, &em);
	pthread_cleanup_pop(1);
	return 0;
}
static void ended(int timed)
{
	int bad = 0; struct sigaction sa = { .sa_handler = hold }, old;
	page = mmap(0, sizeof *page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	sigaction(SIGSEGV, &sa, &old);
	for (int i = 0; i < 5; i++) {
		pthread_t t; event = giving_up = over = 0; pthread_cond_init(&page->c, 0);
		pthread_create(&t, 0, witness, timed ? (void *)1 : 0);
		while (!giving_up) pause_ms(1);
		pthread_mutex_lock(&em); pthread_mutex_unlock(&em); /* It waits. */
		pause_ms(5);
		mprotect(page, sizeof *page, PROT_NONE);
		if (!timed) pthread_cancel(t);
		while (giving_up != 1) pause_ms(1);
		mprotect(page, sizeof *page, PROT_READ | PROT_WRITE);
		pthread_mutex_lock(&em); event = 1;
		pthread_cond_broadcast(&page->c); pthread_cond_destroy(&page->c);
		memset(&page->c, 90, sizeof page->c); over = 1;
		pthread_mutex_unlock(&em);
		struct timespec d = after(0); d.tv_sec += 5;
		if (pthread_timedjoin_np(t, 0, &d)) { bad += 100; break; }
		for (size_t k = 0; k < sizeof page->c; k++) if (((char *)&page->c)[k] != 90) { bad++; break; }
	}
	sigaction(SIGSEGV, &old, 0);
	printf("ended while a waiter %s: bad %d\n", timed ? "times out" : "is cancelled", bad);
}

/* A cancelled waiter owns the mutex in its cleanup, and takes no signal along. */
static void cancelled(void)
{
	int lost = 0; pthread_mutex_init(&m, 0); broken = 0;
	for (int i = 0; i < 1500; i++) {
		pthread_t t[2]; tokens = done = inside = 0; taken = 0;
		pthread_create(t, 0, consumer, (void *)2); pthread_create(t + 1, 0, consumer, (void *)4);
		if (i & 1) usleep(50);
		pthread_cancel(t[0]);
		pthread_mutex_lock(&m); tokens = 1; done = 1; pthread_cond_signal(&c); pthread_mutex_unlock(&m);
		pthread_join(t[0], 0);
		struct timespec d = after(900000000); d.tv_sec += 60;
		pthread_mutex_lock(&m); pthread_mutex_unlock(&m);
		pthread_cond_broadcast(&c);
		if (pthread_timedjoin_np(t[1], 0, &d)) { lost++; break; }
		if (taken != 1 || tokens) lost++;
	}
	printf("cancelled: lost %d broken %d\n", lost, broken);
}

static sem_t s; static long passed;
static void *passer(void *p)
{
	for (int i = 0; i < 20000; i++) { while (sem_wait(&s)); __atomic_add_fetch(&passed, 1, __ATOMIC_RELAXED); sem_post(&s); }
	return 0;
}
int main(void)
{
	alarm(150);
	tokens_test(PTHREAD_MUTEX_NORMAL); tokens_test(PTHREAD_MUTEX_RECURSIVE); tokens_test(PTHREAD_MUTEX_ERRORCHECK);
	short_lives(); ended(1); ended(0); cancelled();
	pthread_t t[4]; sem_init(&s, 0, 2);
	for (int i = 0; i < 4; i++) pthread_create(t + i, 0, passer, 0);
	for (int i = 0; i < 4; i++) pthread_join(t[i], 0);
	int v; sem_getvalue(&s, &v); printf("semaphore: passed %ld value %d\n", passed, v);
	return 0;
}

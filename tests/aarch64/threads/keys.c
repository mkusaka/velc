/* Thread-specific data: signal handlers that use keys while the interrupted
 * code creates, sets and deletes them, reuse of a key, other threads, values that
 * no function gets, fork while other threads create keys, values that a delete
 * makes null in every thread, a key that is not in use, handlers that fork while
 * the interrupted code deletes keys, setuid meanwhile, a key that gets another
 * function while a thread with a value of the old one ends, and a handler that sets a
 * value while a thread ends, for a key whose turn in that round is over. */
#define _GNU_SOURCE
#include <limits.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/ptrace.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <threads.h>
#include <time.h>
#include <unistd.h>
static pthread_key_t fixed;
static volatile int wrong, ticks;
static int a, b;
static void tick(int s) {
	(void)s;
	void *old = pthread_getspecific(fixed);
	if (old && old != &a && old != &b) wrong++;
	pthread_setspecific(fixed, &b);
	if (pthread_getspecific(fixed) != &b) wrong++;
	pthread_setspecific(fixed, old);
	ticks++;
}
static int destroyed;
static void gone(void *p) { __atomic_fetch_add(&destroyed, *(int *)p, __ATOMIC_SEQ_CST); }
static void *worker(void *arg) {
	int bad = 0;
	static int one = 1;
	pthread_key_t own;
	(void)arg;
	for (int i = 0; i < 20000; i++) {
		if (pthread_key_create(&own, gone)) { bad++; continue; }
		if (pthread_getspecific(own)) bad++;
		pthread_setspecific(own, &bad);
		if (pthread_getspecific(own) != &bad) bad++;
		if (i < 19999) pthread_key_delete(own);
	}
	pthread_setspecific(own, &one);
	return (void *)(long)bad;
}
static int calls, ones;
static void called(void *p) { calls++; ones += p == (void *)1; }
static pthread_key_t emptied, one;
static void *leaver(void *arg) {
	pthread_setspecific(emptied, &a);
	pthread_setspecific(emptied, 0);
	pthread_setspecific(one, (void *)1);
	return arg;
}
static int stop, twice, used[PTHREAD_KEYS_MAX];
static void *maker(void *arg) {
	pthread_key_t own;
	while (!__atomic_load_n(&stop, __ATOMIC_SEQ_CST)) {
		if (pthread_key_create(&own, 0)) continue;
		if (__atomic_exchange_n(used + own, 1, __ATOMIC_SEQ_CST)) __atomic_fetch_add(&twice, 1, __ATOMIC_SEQ_CST);
		__atomic_store_n(used + own, 0, __ATOMIC_SEQ_CST);
		pthread_key_delete(own);
	}
	return arg;
}
static int child(void) {
	pthread_key_t own;
	alarm(20);
	if (pthread_key_create(&own, 0) || pthread_setspecific(own, &a) || pthread_getspecific(own) != &a) return 1;
	return pthread_key_delete(own) != 0;
}
static pthread_key_t shared;
static pthread_barrier_t turn;
static void *holder(void *arg) {
	void *seen[3];
	pthread_setspecific(shared, arg);
	seen[0] = pthread_getspecific(shared);
	pthread_barrier_wait(&turn);
	pthread_barrier_wait(&turn);
	seen[1] = pthread_getspecific(shared);
	pthread_setspecific(shared, arg);
	seen[2] = pthread_getspecific(shared);
	return (void *)(long)(seen[0] == arg && !seen[1] && seen[2] == arg);
}
/* The key gets a new use while other threads have values of the old one. */
static void again(void) {
	pthread_t t[3];
	int one = 1, good = 0, rounds = 0;
	pthread_barrier_init(&turn, 0, 4);
	destroyed = 0;
	for (int i = 0; i < 200; i++) {
		pthread_key_t old, k;
		pthread_key_create(&shared, gone);
		old = shared;
		pthread_setspecific(shared, &one);
		for (int j = 0; j < 3; j++) pthread_create(t + j, 0, holder, &one);
		pthread_barrier_wait(&turn);
		pthread_key_delete(shared);
		do pthread_key_create(&k, gone); while (k != old && !pthread_key_delete(k) && ++rounds < 100000);
		good += k == old && !pthread_getspecific(k);
		pthread_barrier_wait(&turn);
		for (int j = 0; j < 3; j++) { void *r; pthread_join(t[j], &r); good += (long)r; }
		pthread_key_delete(k);
	}
	printf("again good=%d destroyed=%d\n", good, destroyed);
}
static int mixed;
static void only_a(void *p) { if (p != &a) __atomic_fetch_add(&mixed, 1, __ATOMIC_SEQ_CST); }
static void only_b(void *p) { if (p != &b) __atomic_fetch_add(&mixed, 1, __ATOMIC_SEQ_CST); }
static void *with_a(void *k) {
	pthread_setspecific(*(pthread_key_t *)k, &a);
	pthread_barrier_wait(&turn);
	return 0;
}
/* The thread may call the old function, or none. */
static void exchanged(void) {
	int failed = 0;
	pthread_barrier_init(&turn, 0, 2);
	for (int i = 0; i < 2000; i++) {
		pthread_key_t old, k;
		pthread_t t;
		failed += pthread_key_create(&old, only_a) || pthread_create(&t, 0, with_a, &old);
		pthread_barrier_wait(&turn);
		pthread_key_delete(old);
		failed += pthread_key_create(&k, only_b) || k != old || pthread_setspecific(k, &b);
		pthread_join(t, 0);
		failed += pthread_getspecific(k) != &b;
		pthread_key_delete(k);
	}
	printf("another function: failed %d mixed %d\n", failed, mixed);
}
static void *late(void *k) { static int one = 1; printf("set %d\n", pthread_setspecific(*(pthread_key_t *)k, &one)); return 0; }
/* What a key that is not in use does is undefined in POSIX. musl does not look. */
static void unused(void) {
	pthread_key_t k;
	pthread_t t;
	destroyed = 0;
	pthread_key_create(&k, gone);
	pthread_setspecific(k, &a);
	printf("delete %d %d", pthread_key_delete(k), !pthread_getspecific(k));
	printf(" %d\n", pthread_key_delete(k));
	printf("set %d", pthread_setspecific(k, &b));
	printf(" %d", pthread_getspecific(k) == &b);
	printf(" %d", tss_set(k, &a) == thrd_success);
	printf(" %d\n", tss_get(k) == &a);
	pthread_create(&t, 0, late, &k);
	pthread_join(t, 0);
	printf("destroyed %d\n", destroyed);
	pthread_key_delete(k);
	printf("gone %d\n", !pthread_getspecific(k));
}
static timer_t shot;
static volatile int forks, unforked;
static void fire(int s) {
	int status = 1;
	pid_t p = fork();
	(void)s;
	if (!p) _exit(0);
	if (waitpid(p, &status, 0) != p || status) unforked++;
	forks++;
	struct itimerspec next = {{0, 0}, {0, 20000 + forks * 7919 % 50000}};
	timer_settime(shot, 0, &next, 0);
}
static void *sleeper(void *arg) { for (;;) pause(); return arg; }
/* Signals are open in the deletes only: in musl a handler that forks during
 * pthread_key_create waits for ever too. */
static int forking(void) {
	pthread_key_t k[64];
	pthread_t t;
	sigset_t set;
	struct sigevent how = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1};
	struct itimerspec first = {{0, 0}, {0, 50000}};
	sigemptyset(&set);
	sigaddset(&set, SIGUSR1);
	sigprocmask(SIG_BLOCK, &set, 0);
	signal(SIGUSR1, fire);
	if (timer_create(CLOCK_MONOTONIC, &how, &shot)) return 1;
	timer_settime(shot, 0, &first, 0);
	for (int part = 1; part <= 2; part++) {
		while (forks < 400 * part) {
			for (int i = 0; i < 64; i++) if (pthread_key_create(k + i, 0)) return 2;
			sigprocmask(SIG_UNBLOCK, &set, 0);
			for (int i = 0; i < 64; i++) if (pthread_key_delete(k[i])) return 3;
			sigprocmask(SIG_BLOCK, &set, 0);
		}
		/* From now on there is a list of threads. */
		if (part == 1 && pthread_create(&t, 0, sleeper, 0)) return 4;
	}
	return unforked != 0;
}
/* A fork that waits blocks the signals, so an alarm would not end it. */
static void handler_forks(void) {
	int status = -1, left = 2000;
	pid_t p = fork();
	if (!p) _exit(forking());
	while (left && waitpid(p, &status, WNOHANG) != p) { usleep(10000); left--; }
	if (!left) { kill(p, SIGKILL); waitpid(p, &status, 0); }
	printf("handlers that fork: hangs %d status %d\n", !left, status);
}
/* A change for all threads has the list while two threads delete keys: one waits for the
 * list with the lock of the keys, the other for that lock. */
static void identities(void) {
	pthread_t t[2];
	int bad = 0;
	stop = 0;
	pthread_create(t, 0, maker, 0);
	pthread_create(t + 1, 0, maker, 0);
	for (int i = 0; i < 3000; i++) bad += setuid(getuid()) != 0;
	__atomic_store_n(&stop, 1, __ATOMIC_SEQ_CST);
	pthread_join(t[0], 0);
	pthread_join(t[1], 0);
	printf("setuid failed=%d\n", bad);
}
/* A thread ends with values for two keys without a function. Between their turns a handler
 * sets a value for a key with one, whose turn was before both. No other function
 * is called in that round, so only the value itself can bring the next one. Another process
 * takes the thread there step by step, so nothing depends on time. */
static struct { uintptr_t near; long gap; int seen, calls; } *show;
static pthread_key_t before, passed, ahead;
#define MARK 0x5ca1ab1e0ddba115
static void late_call(void *p) { show->calls += p == &b; }
static void late_set(int s) {
	(void)s;
	show->seen = !pthread_getspecific(before) && !pthread_getspecific(passed) && pthread_getspecific(ahead);
	pthread_setspecific(before, &b);
}
static void *stepped(void *arg) {
	pthread_setspecific(passed, (void *)MARK);
	pthread_setspecific(ahead, (void *)(MARK + 1));
	show->near = (uintptr_t)__builtin_thread_pointer();
	if (ptrace(PTRACE_TRACEME, 0, 0, 0)) return arg;
	raise(SIGSTOP);
	return arg;
}
static int ending(void) {
	pthread_key_t k;
	pthread_t t;
	alarm(60);
	signal(SIGUSR1, late_set);
	before = passed = PTHREAD_KEYS_MAX;
	while (!pthread_key_create(&k, 0)) {
		if (k < before) { passed = before; before = k; }
		else if (k < passed) passed = k;
		if (k > ahead) ahead = k;
	}
	/* The only free key is this one, and musl begins a round with the key made last. */
	pthread_key_delete(before);
	if (pthread_key_create(&k, late_call) || k != before || ahead <= passed) return 1;
	show->gap = 8L * (ahead - passed);
	return pthread_create(&t, 0, stepped, 0) || pthread_join(t, 0);
}
static long word(pid_t t, uintptr_t at) { return ptrace(PTRACE_PEEKDATA, t, at, 0); }
static int resume(pid_t t, int how) {
	int status;
	return !ptrace(how, t, 0, 0) && waitpid(t, &status, __WALL) == t && WIFSTOPPED(status);
}
static int step(pid_t t) {
#ifdef __aarch64__
	/* After a step an exclusive store fails, so the pair of load and store is one step. */
	unsigned long long r[34];
	struct iovec all = {r, sizeof r};
	if (ptrace(PTRACE_GETREGSET, t, 1, &all)) return 0;
	uintptr_t at = r[32];
	if ((word(t, at) & 0x3fc00000) == 0x08400000) {
		int left = 16;
		while (left-- && (word(t, at) & 0x3fc00000) != 0x08000000) at += 4;
		at += 4;
		long old = word(t, at);
		if (left < 0 || ptrace(PTRACE_POKEDATA, t, at, (old & ~0xffffffffL) | 0xd4200000)) return 0;
		return resume(t, PTRACE_CONT) && !ptrace(PTRACE_POKEDATA, t, at, old);
	}
#endif
	return resume(t, PTRACE_SINGLESTEP);
}
static void round_without_a_call(void) {
	int status = -1, left = 1000000;
	show = mmap(0, sizeof *show, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	pid_t p = fork();
	if (!p) _exit(ending());
	pid_t t = waitpid(-1, &status, __WALL);
	if (t != p) {
		uintptr_t at = show->near - 16384, end = at + 32768;
		while (at < end && (word(t, at) != MARK || word(t, at + show->gap) != MARK + 1)) at += 8;
		if (at == end) printf("no slots\n");
		else while (left-- && word(t, at) && step(t));
		ptrace(PTRACE_DETACH, t, 0, SIGUSR1);
		waitpid(p, &status, 0);
	}
	printf("round without a call: seen %d called %d status %d\n", show->seen, show->calls, status);
}
int main(void) {
	pthread_key_t k, all[200];
	int n = 0, stale = 0, bad = 0;
	pthread_key_create(&k, 0);
	pthread_setspecific(k, &a);
	pthread_key_delete(k);
	printf("deleted first %d\n", pthread_getspecific(k) == 0);
	pthread_key_create(&fixed, 0);
	pthread_setspecific(fixed, &a);
	struct sigaction act = {.sa_handler = tick};
	sigaction(SIGALRM, &act, 0);
	struct itimerval fast = {{0, 200}, {0, 200}}, off = {{0, 0}, {0, 0}};
	setitimer(ITIMER_REAL, &fast, 0);
	while (ticks < 500) {
		if (pthread_key_create(&k, 0)) wrong++;
		if (pthread_getspecific(k)) stale++;
		pthread_setspecific(k, &a);
		if (pthread_getspecific(k) != &a) wrong++;
		pthread_key_delete(k);
		void *v = pthread_getspecific(fixed);
		if (v != &a) wrong++;
		pthread_setspecific(fixed, &a);
	}
	setitimer(ITIMER_REAL, &off, 0);
	printf("handlers wrong=%d stale=%d value=%d\n", wrong, stale, pthread_getspecific(fixed) == &a);
	pthread_t t[4];
	for (int i = 0; i < 4; i++) pthread_create(t + i, 0, worker, 0);
	for (int i = 0; i < 4; i++) { void *r; pthread_join(t[i], &r); bad += (long)r; }
	printf("threads bad=%d destroyed=%d\n", bad, destroyed);
	pthread_create(t, 0, maker, 0);
	pthread_create(t + 1, 0, maker, 0);
	int failed = 0;
	for (int i = 0; i < 2000; i++) {
		int status = 1;
		pid_t p = fork();
		if (!p) _exit(child());
		if (waitpid(p, &status, 0) != p || status) failed++;
	}
	__atomic_store_n(&stop, 1, __ATOMIC_SEQ_CST);
	pthread_join(t[0], 0);
	pthread_join(t[1], 0);
	printf("fork failed=%d twice=%d\n", failed, twice);
	pthread_key_create(&emptied, called);
	pthread_key_create(&one, called);
	pthread_create(t, 0, leaver, 0);
	pthread_join(t[0], 0);
	printf("called %d %d\n", calls, ones);
	pthread_key_delete(emptied);
	pthread_key_create(&k, 0);
	printf("the next key is another %d\n", k != emptied);
	again();
	exchanged();
	unused();
	fflush(stdout);
	identities();
	fflush(stdout);
	handler_forks();
	fflush(stdout);
	round_without_a_call();
	while (!pthread_key_create(all + n, 0)) n++;
	printf("limit %d\n", n);
	printf("tss %d %d\n", tss_set(all[0], &a) == thrd_success, tss_get(all[0]) == &a);
	pthread_key_delete(all[0]);
	printf("deleted %d\n", pthread_getspecific(all[0]) == 0);
	return 0;
}

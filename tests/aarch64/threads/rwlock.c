/* Read-write locks: what init writes, deadlines, who shares a timed lock, and
 * threads that wait, also when the wake of an unlock is lost. */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>
static pthread_rwlock_t lock;
static struct timespec after(long ms) {
	struct timespec t;
	clock_gettime(CLOCK_REALTIME, &t);
	t.tv_sec += ms / 1000;
	t.tv_nsec += ms % 1000 * 1000000;
	if (t.tv_nsec >= 1000000000) { t.tv_sec++; t.tv_nsec -= 1000000000; }
	return t;
}
static int rd(long ms) { struct timespec t = after(ms); return pthread_rwlock_timedrdlock(&lock, &t); }
static int wr(long ms) { struct timespec t = after(ms); return pthread_rwlock_timedwrlock(&lock, &t); }
static void *late_reader(void *arg) {
	/* The seconds are no valid nanoseconds. */
	struct timespec t = after(1000000);
	t.tv_nsec = 5;
	return (void *)(long)pthread_rwlock_timedrdlock(arg, &t);
}
static void *late_writer(void *arg) {
	struct timespec t = after(1000000);
	t.tv_nsec = 5;
	return (void *)(long)pthread_rwlock_timedwrlock(arg, &t);
}
static void say(const char *name, int a, int b, int c, int d) { printf("%s %d %d %d %d\n", name, a, b, c, d); }
static int inside, wrong;
static void *user(void *arg) {
	int writer = arg != 0;
	for (int i = 0; i < 5000; i++) {
		if (writer ? pthread_rwlock_wrlock(&lock) : pthread_rwlock_rdlock(&lock)) wrong++;
		int n = __atomic_add_fetch(&inside, writer ? 1000 : 1, __ATOMIC_SEQ_CST);
		if (writer ? n != 1000 : n >= 1000) wrong++;
		if (i % 500 == 0) usleep(200);
		__atomic_sub_fetch(&inside, writer ? 1000 : 1, __ATOMIC_SEQ_CST);
		if (pthread_rwlock_unlock(&lock)) wrong++;
	}
	return 0;
}
static void words(const char *name) {
	int w[sizeof lock / sizeof(int)];
	memcpy(w, &lock, sizeof w);
	printf("%s", name);
	for (unsigned i = 0; i < sizeof w / sizeof *w; i++) printf(" %d", w[i]);
	printf("\n");
}
/* A thread that gives back a shared lock wakes others after the lock is free. By then
 * another thread of its process can have taken the lock, given it back and unmapped
 * it, and the wake finds nothing. So that thread has to wake them, too. Here the wake
 * of the first thread is lost each time, and the other one has its turn meanwhile. */
static int turn;
static void lost(int s) {
	(void)s;
	__atomic_store_n(&turn, 1, __ATOMIC_SEQ_CST);
	while (__atomic_load_n(&turn, __ATOMIC_SEQ_CST) != 2) usleep(100);
}
static void *first(void *arg) {
	struct { unsigned short code; unsigned char yes, no; unsigned k; } rules[] = {
		{0x20, 0, 0, 0}, {0x15, 0, 5, SYS_futex}, {0x20, 0, 0, 24}, {0x15, 0, 3, 1},
		{0x20, 0, 0, 16}, {0x15, 0, 1, (unsigned)(size_t)&lock}, {6, 0, 0, 0x30000}, {6, 0, 0, 0x7fff0000}};
	struct { unsigned short len; void *rules; } program = {8, rules};
	pthread_rwlock_wrlock(&lock);
	__atomic_store_n(&turn, 3, __ATOMIC_SEQ_CST);
	usleep(50000);
	if (syscall(SYS_prctl, 38, 1, 0, 0, 0) || syscall(SYS_prctl, 22, 2, &program, 0, 0)) printf("no filter\n");
	pthread_rwlock_unlock(&lock);
	return arg;
}
static void *second(void *arg) {
	while (__atomic_load_n(&turn, __ATOMIC_SEQ_CST) != 1) usleep(100);
	int r = pthread_rwlock_wrlock(&lock);
	r |= pthread_rwlock_unlock(&lock);
	__atomic_store_n(&turn, 2, __ATOMIC_SEQ_CST);
	return (void *)(long)r;
}
static void *waiter(void *arg) {
	while (__atomic_load_n(&turn, __ATOMIC_SEQ_CST) != 3) usleep(100);
	int r = rd(3000);
	if (!r) pthread_rwlock_unlock(arg);
	return (void *)(long)r;
}
static void lose(int waiters) {
	pthread_t t[4];
	void *r[4];
	turn = 0;
	pthread_create(t, 0, first, 0);
	pthread_create(t + 1, 0, second, 0);
	for (int i = 0; i < waiters; i++) pthread_create(t + 2 + i, 0, waiter, &lock);
	for (int i = 0; i < 2 + waiters; i++) pthread_join(t[i], r + i);
	say("lost", waiters, (long)r[1], (long)r[2], waiters > 1 ? (long)r[3] : 0);
}
int main(void) {
	pthread_t t[6];
	void *r;
	for (int shared = 0; shared < 2; shared++) {
		pthread_rwlockattr_t attr;
		pthread_rwlockattr_init(&attr);
		pthread_rwlockattr_setpshared(&attr, shared);
		memset(&lock, 0xff, sizeof lock);
		printf("init %d\n", pthread_rwlock_init(&lock, shared ? &attr : 0));
		words("words");
		int a1 = rd(20), a2 = rd(20), a3 = wr(20), a4 = pthread_rwlock_unlock(&lock);
		say("readers", a1, a2, a3, a4);
		a1 = pthread_rwlock_unlock(&lock), a2 = wr(20), a3 = rd(20), a4 = wr(20);
		say("alone", a1, a2, a3, a4);
		static const struct timespec bad[] = {{-1, 0}, {-1, -1}, {-1, 1000000000}, {1, 1000000000}, {1, -1}, {0, 0}, {0, 999999999}};
		for (unsigned i = 0; i < sizeof bad / sizeof *bad; i++)
			printf("deadline %u %d %d\n", i, pthread_rwlock_timedrdlock(&lock, bad + i), pthread_rwlock_timedwrlock(&lock, bad + i));
		for (int i = 0; i < 2; i++) {
			pthread_create(t, 0, i ? late_writer : late_reader, &lock);
			usleep(30000);
			pthread_rwlock_unlock(&lock);
			pthread_join(t[0], &r);
			printf("late %ld\n", (long)r);
		}
		for (int i = 0; i < 6; i++) pthread_create(t + i, 0, user, i % 3 ? 0 : &lock);
		usleep(5000);
		pthread_rwlock_unlock(&lock);
		for (int i = 0; i < 6; i++) pthread_join(t[i], 0);
		printf("users wrong=%d inside=%d\n", wrong, inside);
		a1 = pthread_rwlock_trywrlock(&lock), a2 = pthread_rwlock_tryrdlock(&lock), a3 = pthread_rwlock_unlock(&lock);
		say("free", a1, a2, a3, 0);
	}
	signal(SIGSYS, lost);
	pthread_rwlockattr_t attr;
	pthread_rwlockattr_init(&attr);
	pthread_rwlockattr_setpshared(&attr, 1);
	pthread_rwlock_init(&lock, &attr);
	lose(1);
	lose(1);
	lose(2);
	return 0;
}

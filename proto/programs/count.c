/* User instructions of one operation, from the counter of the processor. */
#define _GNU_SOURCE
#include <linux/perf_event.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <unistd.h>
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER, r;
static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static pthread_once_t o = PTHREAD_ONCE_INIT;
static pthread_spinlock_t s;
static pthread_key_t k;
static void nothing(void) {}
static void *run(void *p) { return p; }
static void lock(void) { pthread_mutex_lock(&m); pthread_mutex_unlock(&m); }
static void recursive(void) { pthread_mutex_lock(&r); pthread_mutex_unlock(&r); }
static void try(void) { pthread_mutex_trylock(&m); pthread_mutex_unlock(&m); }
static void signal_none(void) { pthread_cond_signal(&c); }
static void once(void) { pthread_once(&o, nothing); }
static void spin(void) { pthread_spin_lock(&s); pthread_spin_unlock(&s); }
static void key(void) { pthread_setspecific(k, &k); pthread_getspecific(k); }
static void self(void) { pthread_self(); }
static void cancel(void) { pthread_testcancel(); }
static void thread(void) { pthread_t t; pthread_create(&t, 0, run, 0); pthread_join(t, 0); }
static const struct { const char *name; void (*f)(void); long n; } CASES[] = {
	{"nothing", nothing, 100000}, {"lock+unlock", lock, 100000}, {"recursive lock+unlock", recursive, 100000},
	{"trylock+unlock", try, 100000}, {"signal without waiter", signal_none, 100000}, {"once, done", once, 100000},
	{"spin lock+unlock", spin, 100000}, {"set+getspecific", key, 100000}, {"self", self, 100000},
	{"testcancel", cancel, 100000}, {"create+join (caller)", thread, 2000}};
int main(void) {
	struct perf_event_attr a;
	memset(&a, 0, sizeof a);
	a.type = PERF_TYPE_HARDWARE; a.size = sizeof a; a.config = PERF_COUNT_HW_INSTRUCTIONS;
	a.disabled = 1; a.exclude_kernel = 1; a.exclude_hv = 1;
	int fd = syscall(SYS_perf_event_open, &a, 0, -1, -1, 0);
	if (fd < 0) { perror("perf_event_open"); return 3; }
	pthread_mutexattr_t t;
	pthread_mutexattr_init(&t); pthread_mutexattr_settype(&t, PTHREAD_MUTEX_RECURSIVE); pthread_mutex_init(&r, &t);
	pthread_spin_init(&s, 0); pthread_key_create(&k, 0); pthread_once(&o, nothing);
	double base = 0;
	for (int i = 0; i < sizeof CASES / sizeof *CASES; i++) {
		void (*volatile f)(void) = CASES[i].f;
		uint64_t v = 0;
		f();
		ioctl(fd, PERF_EVENT_IOC_RESET, 0); ioctl(fd, PERF_EVENT_IOC_ENABLE, 0);
		for (long j = CASES[i].n; j--;) f();
		ioctl(fd, PERF_EVENT_IOC_DISABLE, 0);
		if (read(fd, &v, 8) != 8) return 4;
		double each = (double)v / CASES[i].n;
		if (!i) base = each;
		printf("%s\t%.1f\n", CASES[i].name, each - base);
	}
	return 0;
}

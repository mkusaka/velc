/* Threads and locks: signals during a wait, the end of the last thread, dead
   owners, handles of the calling thread, and changes of the user. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <stddef.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <time.h>
#include <linux/filter.h>
#include <linux/seccomp.h>

static struct timespec after(int ms)
{
	struct timespec t;
	clock_gettime(CLOCK_REALTIME, &t);
	t.tv_nsec += ms * 1000000L;
	t.tv_sec += t.tv_nsec / 1000000000;
	t.tv_nsec %= 1000000000;
	return t;
}
static void nap(int ms)
{
	struct timespec t = {ms / 1000, ms % 1000 * 1000000L};
	while (nanosleep(&t, &t));
}
/* Each case has a process of its own; one that hangs ends with a signal. */
static void apart(const char *name, void (*f)(void))
{
	fflush(stdout);
	pid_t pid = fork();
	if (!pid) {
		alarm(8);
		f();
		exit(0);
	}
	int status;
	waitpid(pid, &status, 0);
	printf("%s ended %#x\n", name, status);
}

/* A wait of each kind gets a signal and nothing else. */
static pthread_t waiter;
static volatile int handled;
static void seen(int sig) { handled++; }
static void handler(int flags)
{
	struct sigaction a = {.sa_handler = seen, .sa_flags = flags};
	sigaction(SIGUSR1, &a, 0);
}
static void *poke(void *unused)
{
	nap(100);
	pthread_kill(waiter, SIGUSR1);
	return 0;
}
static sem_t sem;
static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER, held = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static int wait_kind(int kind)
{
	struct timespec t = after(300);
	switch (kind) {
	case 0: return sem_timedwait(&sem, &t) ? errno : 0;
	case 1: return pthread_mutex_timedlock(&held, &t);
	case 2: return pthread_cond_timedwait(&cond, &mutex, &t);
	case 3: return pthread_rwlock_timedrdlock(&rw, &t);
	case 4: return pthread_rwlock_timedwrlock(&rw, &t);
	}
	return -1;
}
static void *hold(void *unused)
{
	pthread_mutex_lock(&held);
	pthread_rwlock_wrlock(&rw);
	for (;;) pause();
}
static void *later(void *unused)
{
	nap(250);
	sem_post(&sem);
	return 0;
}
static void signals_in_waits(void)
{
	static const char *names[] = {"sem", "mutex", "cond", "read", "write"};
	pthread_t holder, t, u;
	waiter = pthread_self();
	sem_init(&sem, 0, 0);
	pthread_create(&holder, 0, hold, 0);
	nap(50);
	pthread_mutex_lock(&mutex);
	for (int round = 0; round < 3; round++) {
		/* The second round has a handler that interrupts; the third
		   shows that its past counts. */
		handler(round == 1 ? 0 : SA_RESTART);
		for (int k = 0; k < 5; k++) {
			pthread_create(&t, 0, poke, 0);
			int e = wait_kind(k);
			pthread_join(t, 0);
			printf("round %d %s: %d after %d signals\n", round, names[k], e, handled);
			handled = 0;
		}
		pthread_create(&t, 0, poke, 0);
		pthread_create(&u, 0, later, 0);
		int r = sem_wait(&sem), e = r ? errno : 0;
		pthread_join(t, 0);
		pthread_join(u, 0);
		if (r) sem_wait(&sem);
		printf("round %d sem_wait: %d %d after %d signals\n", round, r, e, handled);
		handled = 0;
		struct timespec at = after(300);
		pthread_create(&t, 0, poke, 0);
		e = pthread_timedjoin_np(holder, 0, &at);
		pthread_join(t, 0);
		printf("round %d join: %d after %d signals\n", round, e, handled);
		handled = 0;
	}
	fflush(stdout);
	_exit(0);
}

/* A robust mutex whose owner died, before pthread_mutex_consistent. */
static pthread_mutex_t robust;
static void *die_with(void *m)
{
	pthread_mutex_lock(m);
	return 0;
}
static void inconsistent(void)
{
	pthread_t t;
	pthread_mutexattr_t a;
	for (int type = 0; type < 3; type++) for (int protocol = 0; protocol < 2; protocol++) {
		pthread_mutexattr_init(&a);
		pthread_mutexattr_settype(&a, type);
		pthread_mutexattr_setprotocol(&a, protocol);
		pthread_mutexattr_setrobust(&a, 1);
		pthread_mutex_init(&robust, &a);
		pthread_create(&t, 0, die_with, &robust);
		pthread_join(t, 0);
		printf("type %d protocol %d\n", type, protocol);
		R("lock", pthread_mutex_lock(&robust));
		struct timespec at = after(50);
		R("wait", pthread_cond_timedwait(&cond, &robust, &at));
		R("consistent", pthread_mutex_consistent(&robust));
		at = after(50);
		R("wait", pthread_cond_timedwait(&cond, &robust, &at));
		R("unlock", pthread_mutex_unlock(&robust));
	}
}

/* The handlers of exit run in the last thread. */
static void *nothing(void *p) { return p; }
static void at_the_end(void)
{
	int policy;
	struct sched_param param;
	clockid_t clock;
	struct timespec t;
	pthread_t child;
	void *result = 0;
	R("schedule", pthread_getschedparam(pthread_self(), &policy, &param));
	R("clock", pthread_getcpuclockid(pthread_self(), &clock));
	R("time", clock_gettime(clock, &t));
	R("kill", pthread_kill(pthread_self(), 0));
	pthread_mutexattr_t a;
	pthread_mutex_t m;
	pthread_mutexattr_init(&a);
	pthread_mutexattr_settype(&a, PTHREAD_MUTEX_ERRORCHECK);
	pthread_mutex_init(&m, &a);
	R("lock", pthread_mutex_lock(&m));
	R("lock", pthread_mutex_lock(&m));
	R("unlock", pthread_mutex_unlock(&m));
	R("create", pthread_create(&child, 0, nothing, &child));
	R("join", pthread_join(child, &result));
	printf("result %d\n", result == &child);
	fflush(stdout);
}
static void last_main(void)
{
	atexit(at_the_end);
	pthread_exit((void *)7);
}
static pthread_t first;
static void *outlives(void *unused)
{
	R("join main", pthread_join(first, 0));
	return 0;
}
static void last_other(void)
{
	pthread_t t;
	first = pthread_self();
	atexit(at_the_end);
	pthread_create(&t, 0, outlives, 0);
	pthread_exit(0);
}

static void own_handle(void)
{
	struct timespec t = after(50);
	R("tryjoin", pthread_tryjoin_np(pthread_self(), 0));
	R("timedjoin", pthread_timedjoin_np(pthread_self(), 0, &t));
	t.tv_nsec = -1;
	R("bad time", pthread_timedjoin_np(pthread_self(), 0, &t));
}

/* Signal numbers of a running and of a finished thread. */
static void numbers(void)
{
	static const int sigs[] = {0, -1, 65, 64, 128, INT32_MIN};
	pthread_t t;
	signal(64, SIG_IGN);
	for (int i = 0; i < 6; i++) R("self", pthread_kill(pthread_self(), sigs[i]));
	pthread_create(&t, 0, nothing, 0);
	nap(100);
	for (int i = 0; i < 6; i++) R("finished", pthread_kill(t, sigs[i]));
	int policy;
	struct sched_param param = {0};
	R("get", pthread_getschedparam(t, &policy, &param));
	R("set", pthread_setschedparam(t, 0, &param));
	R("priority", pthread_setschedprio(t, 0));
	R("detach", pthread_detach(t));
	/* The handler of cancellation is there, and nobody asked for it. */
	pthread_create(&t, 0, nothing, 0);
	pthread_cancel(t);
	pthread_join(t, 0);
	R("33", pthread_kill(pthread_self(), 33));
	pthread_testcancel();
}

/* The kernel does not know the list of robust mutexes. */
static void no_list(void)
{
	struct sock_filter f[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_set_robust_list, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | ENOSYS),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
	};
	struct sock_fprog p = {4, f};
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	R("filter", prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p));
	pthread_mutexattr_t a;
	pthread_mutexattr_init(&a);
	R("robust", pthread_mutexattr_setrobust(&a, 1));
	pthread_mutex_init(&robust, &a);
	R("lock", pthread_mutex_lock(&robust));
	R("unlock", pthread_mutex_unlock(&robust));
	R("trylock", pthread_mutex_trylock(&robust));
	R("unlock", pthread_mutex_unlock(&robust));
	pthread_t t;
	pthread_create(&t, 0, die_with, &robust);
	pthread_join(t, 0);
	R("after the owner", pthread_mutex_trylock(&robust));
	fflush(stdout);
}

/* The next thread gets the number of the owner that ended. */
static pthread_mutex_t owned[3];
static int ids[2];
static void *own(void *unused)
{
	ids[0] = gettid();
	for (int i = 0; i < 3; i++) pthread_mutex_lock(owned + i);
	return 0;
}
static void *same_number(void *unused)
{
	ids[1] = gettid();
	for (int i = 0; i < 3; i++) {
		struct timespec t = after(50);
		R("trylock", pthread_mutex_trylock(owned + i));
		R("timedlock", pthread_mutex_timedlock(owned + i, &t));
		if (i) R("unlock", pthread_mutex_unlock(owned + i));
	}
	return 0;
}
static void reused(void)
{
	pthread_t t;
	pthread_mutexattr_t a;
	pthread_mutexattr_init(&a);
	for (int i = 0; i < 3; i++) {
		pthread_mutexattr_settype(&a, i);
		pthread_mutex_init(owned + i, &a);
	}
	pthread_create(&t, 0, own, 0);
	pthread_join(t, 0);
	nap(20);
	char text[20];
	sprintf(text, "%d", ids[0] - 1);
	put("/proc/sys/kernel/ns_last_pid", text);
	pthread_create(&t, 0, same_number, 0);
	pthread_join(t, 0);
	printf("same number %d\n", ids[0] == ids[1]);
}

/* A change of the user reaches every thread, also without /proc. */
static sem_t go, done;
static void *shows(void *unused)
{
	sem_wait(&go);
	gid_t g[3];
	getresgid(g, g + 1, g + 2);
	printf("thread has %d %d %d\n", g[0], g[1], g[2]);
	sem_post(&done);
	return 0;
}
static void users(void)
{
	pthread_t t[3];
	sem_init(&go, 0, 0);
	sem_init(&done, 0, 0);
	R("mount", mount("none", "/proc", "tmpfs", 0, 0));
	R("alone", setegid(1));
	for (int i = 0; i < 3; i++) pthread_create(t + i, 0, shows, 0);
	R("setresgid", setresgid(2, 2, 0));
	for (int i = 0; i < 3; i++) sem_post(&go), sem_wait(&done);
	for (int i = 0; i < 3; i++) pthread_join(t[i], 0);
	R("alone again", setresgid(3, 3, 0));
	R("no such", setgid(-1));
}

/* Whoever returns from a shared barrier may unmap it. */
static pthread_barrier_t start, stop, *common;
static int unmapped;
enum { ROUNDS = 4000 };
static void *meets(void *unused)
{
	for (int i = 0; i < ROUNDS; i++) {
		pthread_barrier_wait(&start);
		pthread_barrier_wait(common);
		if (!__sync_lock_test_and_set(&unmapped, 1)) munmap(common, 4096);
		pthread_barrier_wait(&stop);
	}
	return 0;
}
static void unmapping(void)
{
	pthread_barrierattr_t a;
	pthread_t t[3];
	pthread_barrierattr_init(&a);
	pthread_barrierattr_setpshared(&a, PTHREAD_PROCESS_SHARED);
	pthread_barrier_init(&start, 0, 4);
	pthread_barrier_init(&stop, 0, 4);
	for (int i = 0; i < 3; i++) pthread_create(t + i, 0, meets, 0);
	for (int i = 0; i < ROUNDS; i++) {
		common = mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
		pthread_barrier_init(common, &a, 3);
		unmapped = 0;
		pthread_barrier_wait(&start);
		pthread_barrier_wait(&stop);
	}
	for (int i = 0; i < 3; i++) pthread_join(t[i], 0);
	printf("rounds %d\n", ROUNDS);
}

int main(int argc, char **argv)
{
	apart("signals", signals_in_waits);
	apart("inconsistent", inconsistent);
	apart("last main", last_main);
	apart("last other", last_other);
	apart("own handle", own_handle);
	apart("numbers", numbers);
	apart("no list", no_list);
	apart("reused", reused);
	apart("users", users);
	apart("unmapping", unmapping);
}

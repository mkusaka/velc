/* Instructions of one operation in user mode: a child does it between two stops, and
 * the parent takes it there in single steps. A pair of exclusive instructions of
 * AArch64 never succeeds in single steps, so it runs up to the instruction after it. */
#define _GNU_SOURCE
#include <elf.h>
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/ptrace.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER, r, e;
static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static pthread_once_t o = PTHREAD_ONCE_INIT;
static pthread_spinlock_t s;
static pthread_barrier_t b;
static pthread_key_t k;
static void none(void) {}
static void nothing(void) {}
static void lock(void) { pthread_mutex_lock(&m); }
static void unlock(void) { pthread_mutex_unlock(&m); }
static void lock_recursive(void) { pthread_mutex_lock(&r); }
static void unlock_recursive(void) { pthread_mutex_unlock(&r); }
static void lock_checked(void) { pthread_mutex_lock(&e); }
static void unlock_checked(void) { pthread_mutex_unlock(&e); }
static void try(void) { pthread_mutex_trylock(&m); }
static void signal_none(void) { pthread_cond_signal(&c); }
static void broadcast_none(void) { pthread_cond_broadcast(&c); }
static void once(void) { pthread_once(&o, none); }
static void spin(void) { pthread_spin_lock(&s); }
static void unspin(void) { pthread_spin_unlock(&s); }
static void set(void) { pthread_setspecific(k, &k); }
static void get(void) { pthread_getspecific(k); }
static void self(void) { pthread_self(); }
static void test(void) { pthread_testcancel(); }
static void barrier(void) { pthread_barrier_wait(&b); }
static const struct { const char *name; void (*f)(void); } CASES[] = {
	{"nothing", nothing}, {"lock", lock}, {"unlock", unlock}, {"lock recursive", lock_recursive}, {"unlock recursive", unlock_recursive},
	{"lock errorcheck", lock_checked}, {"unlock errorcheck", unlock_checked}, {"trylock", try}, {"unlock again", unlock},
	{"signal, no waiter", signal_none}, {"broadcast, no waiter", broadcast_none}, {"once, done", once}, {"spin lock", spin}, {"spin unlock", unspin},
	{"setspecific", set}, {"getspecific", get}, {"self", self}, {"testcancel", test}, {"barrier of one", barrier}};
enum { N = sizeof CASES / sizeof *CASES };
static uint64_t place(pid_t p) {
#ifdef __aarch64__
	uint64_t regs[34];
	struct iovec v = {regs, sizeof regs};
	ptrace(PTRACE_GETREGSET, p, (void *)NT_PRSTATUS, &v);
	return regs[32];
#else
	return 0;
#endif
}
/* The number of instructions that this step did, or 0 if the child stopped by itself. */
static long step(pid_t p) {
	int st;
#ifdef __aarch64__
	uint64_t pc = place(p);
	uint32_t code = ptrace(PTRACE_PEEKTEXT, p, (void *)pc, 0);
	if ((code & 0x3fe00000) == 0x08400000) { /* load exclusive */
		uint64_t end = pc;
		uint64_t stops[12]; long old[12]; int n = 0;
		for (int i = 1; i < 16; i++) {
			code = ptrace(PTRACE_PEEKTEXT, p, (void *)(pc + 4 * i), 0);
			if ((code & 0xff000010) == 0x54000000 || (code & 0x7e000000) == 0x34000000)
				stops[n++] = pc + 4 * i + ((int64_t)(int32_t)(code << 8) >> 13) * 4;
			if ((code & 0x3fe00000) == 0x08000000) { end = pc + 4 * i + 4; break; }
		}
		stops[n++] = end;
		for (int i = 0; i < n; i++) {
			old[i] = ptrace(PTRACE_PEEKTEXT, p, (void *)stops[i], 0);
		}
		for (int i = 0; i < n; i++) ptrace(PTRACE_POKETEXT, p, (void *)stops[i], (old[i] & ~0xffffffffL) | 0xd4200000);
		ptrace(PTRACE_CONT, p, 0, 0);
		waitpid(p, &st, 0);
		uint64_t now = place(p);
		for (int i = n; i--;) ptrace(PTRACE_POKETEXT, p, (void *)stops[i], old[i]);
		if (!WIFSTOPPED(st) || WSTOPSIG(st) != SIGTRAP) return -1;
		/* A jump out of the pair: everything up to the jump. */
		long done = (end - pc) / 4;
		if (now != end)
			for (int i = 1; i < 16; i++) {
				code = ptrace(PTRACE_PEEKTEXT, p, (void *)(pc + 4 * i), 0);
				if (pc + 4 * i + ((int64_t)(int32_t)(code << 8) >> 13) * 4 == now) { done = i + 1; break; }
			}
		return done;
	}
#endif
	ptrace(PTRACE_SINGLESTEP, p, 0, 0);
	if (waitpid(p, &st, 0) != p || !WIFSTOPPED(st)) return -1;
	return WSTOPSIG(st) == SIGTRAP;
}
int main(void) {
	pthread_mutexattr_t t;
	pthread_mutexattr_init(&t);
	pthread_mutexattr_settype(&t, PTHREAD_MUTEX_RECURSIVE); pthread_mutex_init(&r, &t);
	pthread_mutexattr_settype(&t, PTHREAD_MUTEX_ERRORCHECK); pthread_mutex_init(&e, &t);
	pthread_spin_init(&s, 0); pthread_key_create(&k, 0); pthread_once(&o, none); pthread_barrier_init(&b, 0, 1);
	pid_t p = fork();
	if (!p) {
		ptrace(PTRACE_TRACEME, 0, 0, 0);
		pid_t me = getpid();
		for (int round = 0; round < 2; round++)
			for (int i = 0; i < N; i++) {
				void (*volatile f)(void) = CASES[i].f;
				if (round) kill(me, SIGSTOP);
				f();
				if (round) kill(me, SIGSTOP);
			}
		_exit(0);
	}
	long base = 0;
	int st;
	for (int i = 0; i < N; i++) {
		if (waitpid(p, &st, 0) != p || !WIFSTOPPED(st)) return 4;
		long n = 0, one;
		while ((one = step(p)) > 0) n += one;
		if (one < 0) return 5;
		if (!i) base = n;
		printf("%s\t%ld\n", CASES[i].name, n - base);
		ptrace(PTRACE_CONT, p, 0, 0);
	}
	waitpid(p, &st, 0);
	return 0;
}

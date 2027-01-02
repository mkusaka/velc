/* The part of a worker that is the same for every target. It is linked with the
 * library under test, so it uses little of it, and never between two calls of a
 * target: raw system calls, no locale, no allocation. */
#define _GNU_SOURCE
#include <limits.h>
#include <linux/futex.h>
#include <signal.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>
#include "fuzz.h"
#include "shared.h"

static struct shared *S;
/* hooks.c */
void fuzz_watch(struct shared *s, int most, unsigned mask);
unsigned char *fuzz_counters(int kind, size_t *n);
static unsigned char *counters, *regions;
static size_t edges, region_bytes;
static unsigned side, now;
static int begin;       /* buffers begin behind a guard instead of ending before one */

/* Input */
static unsigned char input[INPUT_MAX];
static size_t input_size, input_at;
unsigned byte(void) { return input_at < input_size ? input[input_at++] : 0; }
size_t left(void) { return input_size - input_at; }
const unsigned char *rest(void) { return input + input_at; }
const unsigned char *part(size_t n)
{
	if (n > left()) return 0;
	input_at += n;
	return input + input_at - n;
}

/* Guarded buffers */
enum { SLOTS = 24, SPAN = 1 << 18 };
static unsigned char *slots;
static size_t page;
static struct { unsigned char *at, *was; size_t size; int output; } used[SLOTS];
static unsigned char originals[SLOTS * 4 * INPUT_MAX];
static size_t originals_at;
static unsigned live;
static void die(const char *why) { if (write(2, why, strlen(why)) < 0) {} _exit(99); }
static unsigned char *place(size_t n)
{
	if (live == SLOTS || n > SPAN) die("fuzz: too many or too large buffers\n");
	unsigned char *slot = slots + live * (SPAN + page);
	return begin ? slot : slot + SPAN - n;
}
/* The bytes beside a buffer in its slot. */
static void beside(size_t n, unsigned char *at, unsigned char **from, size_t *length)
{
	size_t most = SPAN - n < 64 ? SPAN - n : 64;
	*from = begin ? at + n : at - most, *length = most;
}
void *copy(const void *bytes, size_t n)
{
	unsigned char *at = place(n);
	if (originals_at + n > sizeof originals) die("fuzz: too much input\n");
	used[live].at = at, used[live].size = n, used[live].output = 0;
	used[live].was = originals + originals_at;
	originals_at += n;
	if (n) memcpy(at, bytes, n), memcpy(used[live].was, bytes, n);
	live++;
	return at;
}
char *text(const void *bytes, size_t n)
{
	static char buffer[INPUT_MAX + 1];
	n = strnlen(bytes, n);
	memcpy(buffer, bytes, n), buffer[n] = 0;
	return copy(buffer, n + 1);
}
wchar_t *wide(const unsigned char *bytes, size_t n)
{
	static wchar_t buffer[INPUT_MAX + 1];
	size_t k = 0;
	for (size_t i = 0; i < n && bytes[i]; k++)
		if (bytes[i] < 0x80 || i + 1 == n) buffer[k] = bytes[i++];
		else buffer[k] = (bytes[i] & 0x7f) << 8 | bytes[i + 1], i += 2;
	buffer[k] = 0;
	return copy(buffer, (k + 1) * sizeof *buffer);
}
void *room(size_t n)
{
	unsigned char *at = place(n), *from;
	size_t length;
	memset(at, 0xa5, n);
	beside(n, at, &from, &length);
	memset(from, 0xa5, length);
	used[live].at = at, used[live].size = n, used[live].output = 1;
	live++;
	return at;
}
static void check_buffers(void)
{
	for (unsigned i = 0; i < live; i++)
		if (used[i].output) {
			unsigned char *from;
			size_t length, bad = 0;
			beside(used[i].size, used[i].at, &from, &length);
			for (size_t k = 0; k < length; k++) bad += from[k] != 0xa5;
			if (bad) put_int("written beside an output", i);
		} else if (used[i].size && memcmp(used[i].at, used[i].was, used[i].size)) put_int("changed an input", i);
}

/* Output: label, 0, length, bytes */
static void raw(const void *bytes, size_t n)
{
	struct result *r = &S->result[side][now];
	const unsigned char *b = bytes;
	size_t kept = r->size < OUTPUT_MAX ? OUTPUT_MAX - r->size : 0;
	/* The result of the marked call is here, so musl has no excuse from now on. */
	if (side == MUSL) r->flags &= ~ENDLESS;
	if (kept > n) kept = n;
	if (kept) memcpy(S->out[side][now] + r->size, b, kept);
	for (size_t i = kept; i < n; i++) r->rest = (r->rest ^ b[i]) * 1099511628211u;
	r->size += n;
}
void put(const char *label, const void *bytes, size_t n)
{
	uint32_t length = n;
	raw(label, strlen(label) + 1), raw(&length, 4), raw(bytes, n);
}
void put_int(const char *label, long long value) { put(label, &value, sizeof value); }
void put_text(const char *label, const char *s)
{
	if (s) put(label, s, strlen(s));
	else put_int(label, -1);
}
void put_at(const char *label, const void *p, const void *base)
{
	put_int(label, p ? (const char *)p - (const char *)base : LLONG_MIN);
}

static void mark(const char *name, uint32_t flag)
{
	struct result *r = &S->result[side][now];
	unsigned i;
	r->flags |= flag;
	if (side != VELC) return;
	for (i = 0; i < NAMES - 1 && S->names[i][0] && strcmp(S->names[i], name); i++);
	if (!S->names[i][0]) strncpy(S->names[i], name, sizeof S->names[i] - 1);
	r->name = i;
}
int uncompared(const char *name, int condition)
{
	if (condition) mark(name, UNCOMPARED);
	return condition && side == MUSL;
}
int undefined(const char *name, int condition)
{
	if (condition) mark(name, UNCOMPARED);
	return condition;
}
void endless(const char *name, int condition)
{
	if (condition) mark(name, ENDLESS);
}
int instead(const char *name, int condition)
{
	return *name && condition && side == MUSL;
}

static void wake(unsigned state)
{
	__atomic_store_n(&S->state[side], state, __ATOMIC_SEQ_CST);
	syscall(SYS_futex, &S->state[side], FUTEX_WAKE, 1, 0, 0, 0);
}
static void crashed(int number, siginfo_t *info, void *context)
{
	struct result *r = &S->result[side][now];
	ucontext_t *u = context;
	r->flags |= DIED, r->signal = number, r->address = (uintptr_t)info->si_addr;
#ifdef __aarch64__
	r->pc = u->uc_mcontext.pc;
#else
	r->pc = u->uc_mcontext.gregs[16];
#endif
	wake(DEAD);
	syscall(SYS_exit_group, 98);
}

/* A piece of work in a process of its own, whose coverage counts for this one. */
static struct { int signal; uint64_t pc, address; unsigned char bytes[]; } *report;
static void leave(int status)
{
	if (edges) memcpy(report->bytes, counters, edges);
	if (region_bytes) memcpy(report->bytes + edges, regions, region_bytes);
	syscall(SYS_exit_group, status);
}
static void child_crashed(int number, siginfo_t *info, void *context)
{
	ucontext_t *u = context;
	report->signal = number, report->address = (uintptr_t)info->si_addr;
#ifdef __aarch64__
	report->pc = u->uc_mcontext.pc;
#else
	report->pc = u->uc_mcontext.gregs[16];
#endif
	leave(98);
}
static void limits(void)
{
	setrlimit(RLIMIT_CPU, &(struct rlimit){2, 4});
	setrlimit(RLIMIT_AS, &(struct rlimit){1ul << 32, 1ul << 32});
}
#ifdef __x86_64__
#include <sys/ptrace.h>
#include <sys/user.h>
/* The handler of a child sees only the 0 that it came to, not who sent it there:
 * the work again, one instruction at a time. 0 if it does not get to 0 again. */
static uint64_t before_zero(void (*work)(void))
{
	int status;
	uint64_t last = 0;
	struct user_regs_struct r;
	pid_t p = fork();
	if (p < 0) die("fuzz: fork\n");
	if (!p) {
		limits();
		if (ptrace(PTRACE_TRACEME, 0, 0, 0) || raise(SIGSTOP)) die("fuzz: ptrace\n");
		work();
		leave(0);
	}
	while (waitpid(p, &status, 0) != p);
	if (!WIFSTOPPED(status)) die("fuzz: ptrace\n");
	for (long n = 0; n < 1 << 22 && WIFSTOPPED(status) && (WSTOPSIG(status) == SIGSTOP || WSTOPSIG(status) == SIGTRAP); n++) {
		if (ptrace(PTRACE_GETREGS, p, 0, &r)) die("fuzz: ptrace\n");
		if (!r.rip) break;
		last = r.rip;
		if (ptrace(PTRACE_SINGLESTEP, p, 0, 0)) die("fuzz: ptrace\n");
		while (waitpid(p, &status, 0) != p);
	}
	int there = WIFSTOPPED(status) && !ptrace(PTRACE_GETREGS, p, 0, &r) && !r.rip;
	if (WIFSTOPPED(status)) {
		kill(p, SIGKILL);
		while (waitpid(p, &status, 0) != p);
	}
	return there ? last : 0;
}
#endif
/* pc is where the child died; for a jump to 0 on x86-64, where it jumped from. */
int in_child(void (*work)(void), unsigned long *pc, unsigned long *address)
{
	size_t size = sizeof *report + edges + region_bytes;
	int status;
	if (!report && (report = mmap(0, size, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0)) == MAP_FAILED) die("fuzz: mmap\n");
	memset(report, 0, size);
	/* The hooks of the child move this, and where they write can be left in a register. */
	unsigned ring = S->ring_at;
	pid_t p = fork();
	if (p < 0) die("fuzz: fork\n");
	if (!p) {
		static const int fatal[] = {SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT, SIGTRAP, SIGXCPU, SIGSYS};
		struct sigaction act = {.sa_sigaction = child_crashed, .sa_flags = SA_SIGINFO | SA_ONSTACK};
		for (unsigned i = 0; i < sizeof fatal / sizeof *fatal; i++) sigaction(fatal[i], &act, 0);
		limits();
		work();
		leave(0);
	}
	while (waitpid(p, &status, 0) != p);
	if (edges) memcpy(counters, report->bytes, edges);
	if (region_bytes) memcpy(regions, report->bytes + edges, region_bytes);
	*pc = report->pc, *address = report->address;
#ifdef __x86_64__
	if (report->signal && !report->pc) S->ring_at = ring, *pc = before_zero(work);
#else
	(void)ring;
#endif
	return report->signal ? report->signal : WIFSIGNALED(status) ? WTERMSIG(status) : 0;
}

static int count_class(unsigned n)
{
	if (S->coarse) return n < 2 ? 1 : n < 16 ? 2 : 4;
	return n < 4 ? 1 << (n - 1) : n < 8 ? 8 : n < 16 ? 16 : n < 32 ? 32 : n < 128 ? 64 : 128;
}
/* Time of the processor. */
static uint64_t clock_now(void)
{
	struct timespec t;
	syscall(SYS_clock_gettime, CLOCK_THREAD_CPUTIME_ID, &t);
	return t.tv_sec * 1000000000ull + t.tv_nsec;
}
static void run(int guard)
{
	begin = guard, live = 0, originals_at = 0, input_at = 0;
	uint64_t from = clock_now();
	fuzz_one();
	S->result[side][now].nanoseconds += clock_now() - from;
	check_buffers();
}

int main(int argc, char **argv)
{
	static const int fatal[] = {SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT, SIGTRAP};
	static unsigned char stack[1 << 16];
	counters = fuzz_counters(0, &edges), regions = fuzz_counters(1, &region_bytes);

	if (argc < 2) return 2;
	side = argv[1][0] - '0';
	struct shared *s = mmap(0, sizeof *S, PROT_READ | PROT_WRITE, MAP_SHARED, SHARED_FD, 0);
	if (s == MAP_FAILED) return 2;
	page = sysconf(_SC_PAGESIZE);
	slots = mmap(0, SLOTS * (SPAN + page) + page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	if (slots == MAP_FAILED) return 2;
	slots += page;
	for (int i = 0; i < SLOTS; i++) if (mprotect(slots + i * (SPAN + page), SPAN, PROT_READ | PROT_WRITE)) return 2;
	if (edges > EDGES_MAX) return 2;
	if (side == VELC) {
		size_t at = 0;
		for (int i = 0; fuzz_words[i]; i++) {
			size_t n = strlen(fuzz_words[i]);
			if (at + n + 2 > WORDS || n > 255) return 2;
			s->words[at++] = n, memcpy(s->words + at, fuzz_words[i], n), at += n;
		}
		s->words[at] = 0;
		s->edges = edges, s->input_max = fuzz_max;
	}
	fuzz_setup();
	sigaltstack(&(stack_t){.ss_sp = stack, .ss_size = sizeof stack}, 0);
	struct sigaction act = {.sa_sigaction = crashed, .sa_flags = SA_SIGINFO | SA_ONSTACK};
	for (unsigned i = 0; i < sizeof fatal / sizeof *fatal; i++) sigaction(fatal[i], &act, 0);
	S = s;
	for (;;) {
		unsigned state;
		while ((state = __atomic_load_n(&S->state[side], __ATOMIC_SEQ_CST)) == ASLEEP)
			syscall(SYS_futex, &S->state[side], FUTEX_WAIT, ASLEEP, 0, 0, 0);
		if (state == QUIT) break;
		for (now = S->first[side]; now < S->count; now++) {
			__atomic_store_n(&S->at[side], now, __ATOMIC_SEQ_CST);
			S->result[side][now] = (struct result){0};
			input_size = S->sizes[now];
			memcpy(input, S->in[now], input_size);
			uint32_t hash = 2166136261u;
			for (size_t i = 0; i < input_size; i++) hash = (hash ^ input[i]) * 16777619u;
			if (edges) memset(counters, 0, edges);
			fuzz_watch(S, 256, hash & 0x300 ? 0 : 63);
			run(S->both ? 0 : hash >> 16 & 1);
			if (S->both) run(1);
			fuzz_watch(S, 0, 0);
			for (size_t i = 0; i < edges; ) {
				uint64_t word;
				if (i + 8 <= edges && (memcpy(&word, counters + i, 8), !word)) { i += 8; continue; }
				size_t end = i + 8 < edges ? i + 8 : edges;
				for (; i < end; i++) if (counters[i]) {
					int class = count_class(counters[i]);
					if (!(S->seen[i] & class)) S->seen[i] |= class, S->result[side][now].flags |= FRESH;
				}
			}
		}
		wake(ASLEEP);
	}
	/* A build with -Cinstrument-coverage gives its counters to run.py. */
	if (side == VELC && region_bytes) {
		if (region_bytes > COUNTERS_MAX) die("fuzz: too many counters\n");
		memcpy(S->counters, regions, region_bytes);
		S->counter_bytes = region_bytes;
	}
	_exit(0);
}

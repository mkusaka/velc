/* step MARK PROGRAM ARGUMENT...: the address of each instruction that a static program runs between
 * its first and its second call of the function at MARK, in order. Linux, x86-64 and AArch64. */
#define _GNU_SOURCE
#include <elf.h>
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/ptrace.h>
#include <sys/uio.h>
#include <sys/user.h>
#include <sys/wait.h>
#include <unistd.h>

static pid_t child;
static void need(int ok, const char *what) { if (!ok) { perror(what); kill(child, SIGKILL); exit(2); } }

static uint64_t place(void)
{
	struct user_regs_struct r;
	struct iovec v = {&r, sizeof r};
	need(!ptrace(PTRACE_GETREGSET, child, (void *)NT_PRSTATUS, &v), "registers");
#ifdef __x86_64__
	return r.rip;
#else
	return r.pc;
#endif
}

static int go(int how)
{
	int status;
	need(!ptrace(how, child, 0, 0), "step");
	need(waitpid(child, &status, 0) == child, "wait");
	if (WIFEXITED(status) || WIFSIGNALED(status)) return 0;
	need(WSTOPSIG(status) == SIGTRAP, "signal");
	return 1;
}

#ifdef __aarch64__
static uint32_t word(uint64_t at)
{
	errno = 0;
	uint64_t v = ptrace(PTRACE_PEEKTEXT, child, (void *)(at & ~7), 0);
	need(!errno, "peek");
	return v >> (at & 4 ? 32 : 0);
}
static void put(uint64_t at, uint32_t w)
{
	uint64_t v = ptrace(PTRACE_PEEKTEXT, child, (void *)(at & ~7), 0);
	int s = at & 4 ? 32 : 0;
	need(!ptrace(PTRACE_POKETEXT, child, (void *)(at & ~7), (void *)((v & ~(0xffffffffull << s)) | (uint64_t)w << s)), "poke");
}
/* A step between a load and a store of an exclusive pair makes the store fail for ever. Run
 * from the load to behind the store, or to where a branch between them goes. */
static int exclusive(uint64_t at, int print)
{
	uint64_t stop[4], end = 0;
	uint32_t old[4];
	int n = 0, alive;
	if ((word(at) & 0x3fc00000) != 0x08400000) return -1;
	for (uint64_t p = at + 4; p < at + 64 && !end; p += 4) {
		uint32_t w = word(p);
		if ((w & 0x3fc00000) == 0x08000000) end = p + 4;
		else if ((w & 0xff000010) == 0x54000000 || (w & 0x7e000000) == 0x34000000) {
			need(n < 3, "branches");
			stop[n++] = p + ((int64_t)((uint64_t)(w >> 5 & 0x7ffff) << 45) >> 43);
		}
	}
	need(end != 0, "no store");
	stop[n++] = end;
	for (int i = 0; i < n; i++) old[i] = word(stop[i]);
	for (int i = 0; i < n; i++) put(stop[i], 0xd4200000);
	alive = go(PTRACE_CONT);
	uint64_t to = alive ? place() : 0;
	for (int i = n; i--;) if (alive) put(stop[i], old[i]);
	/* If a branch left, those behind it did not run; the reader sees where it goes on. */
	if (print) for (uint64_t p = at; p < end; p += 4) printf("%lx%s\n", (unsigned long)p, to == end ? "" : " left");
	return alive;
}
#endif

int main(int argc, char **argv)
{
	int status, seen = 0;
	need(argc > 2, "usage");
	uint64_t mark = strtoull(argv[1], 0, 16);
	child = fork();
	if (!child) {
		ptrace(PTRACE_TRACEME, 0, 0, 0);
		execv(argv[2], argv + 2);
		_exit(127);
	}
	need(waitpid(child, &status, 0) == child && WIFSTOPPED(status), "start");
#ifdef __x86_64__
	/* The start is long; run to the first mark. */
	long first = ptrace(PTRACE_PEEKTEXT, child, (void *)mark, 0);
	need(!ptrace(PTRACE_POKETEXT, child, (void *)mark, (void *)((first & ~255l) | 0xcc)), "poke");
	need(go(PTRACE_CONT), "ended before the mark");
	need(!ptrace(PTRACE_POKETEXT, child, (void *)mark, (void *)first), "poke");
	struct user_regs_struct r;
	need(!ptrace(PTRACE_GETREGS, child, 0, &r), "registers");
	r.rip = mark;
	need(!ptrace(PTRACE_SETREGS, child, 0, &r), "registers");
#else
	uint32_t first = word(mark);
	put(mark, 0xd4200000);
	need(go(PTRACE_CONT), "ended before the mark");
	put(mark, first);
#endif
	for (;;) {
		uint64_t at = place();
		if (at == mark && ++seen == 2) break;
#ifdef __aarch64__
		int done = exclusive(at, 1);
		if (done >= 0) {
			if (!done) break;
			continue;
		}
#endif
		printf("%lx\n", (unsigned long)at);
		if (!go(PTRACE_SINGLESTEP)) break;
	}
	kill(child, SIGKILL);
	return seen == 2 ? 0 : 1;
}
